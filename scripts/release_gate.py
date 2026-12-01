"""Fail closed on personal build paths in the public tree or release packages.

NSIS is inspected without installing it, using a developer's 7-Zip-compatible
CLI. That inspection tool is never included in Convertine distributions.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import zipfile
from release_support import project_version

# These exact members of the pinned Windows wheels contain upstream CI paths.
# Limit the exception to the standard hosted Windows account and unchanged bytes.
UPSTREAM_RUNNER_MEMBERS = {
    'specialty/packages/numpy/__config__.py': '6f45261856e649dc5cedc0a9390f0cd32fa33e693de00508836c458316dc52f7',
    'specialty/packages/numpy-2.5.5.dist-info/DELVEWHEEL': '1010acf818059085f93567c50eec94d1ec098a92c9de7421ccfa0bb2c434a7e9',
    'specialty/packages/rawpy/_rawpy.cp313-win_amd64.pyd': '8e3d93e3d48667b6bf146ed8f1e4446321cec9133b76394c29648095a2188dd8',
    'specialty/packages/contourpy/util/_build_config.py': 'ddad4b8af2826f8f778374e02f96b25960f009586eb5f5f4c1d3402d355c86fe',
}
# Assemble the shared account name so the source audit can scan this file too.
HOSTED_RUNNER_ACCOUNT = 'runner' + 'admin'
HOSTED_RUNNER_PROFILE = 'c:/users/' + HOSTED_RUNNER_ACCOUNT
HOSTED_RUNNER_PATTERNS = {
    'USERNAME': HOSTED_RUNNER_ACCOUNT,
    'profile-user': HOSTED_RUNNER_ACCOUNT,
    'USERPROFILE': HOSTED_RUNNER_PROFILE,
    'profile': HOSTED_RUNNER_PROFILE,
}

def personal_patterns(root: Path) -> dict[str, str]:
    patterns = {'profile': str(Path.home()), 'worktree': str(root.resolve())}
    if root.name.casefold() != 'convertine':
        patterns['worktree-leaf'] = root.name
    for key in ['USERPROFILE', 'CARGO_HOME', 'RUSTUP_HOME', 'USERNAME', 'COMPUTERNAME']:
        value = os.environ.get(key)
        if value and len(value) >= 3: patterns[key] = value
    patterns['profile-user'] = Path.home().name
    hostname = socket.gethostname()
    if len(hostname) >= 4: patterns['hostname'] = hostname
    email = subprocess.run(['git', 'config', 'user.email'], cwd=root, capture_output=True, text=True).stdout.strip()
    if email: patterns['personal-email'] = email
    return patterns

def find_sensitive(data: bytes, patterns: dict[str, str]) -> list[str]:
    lowered = data.lower()
    decoded = []
    if any(not value.isascii() for value in patterns.values()):
        decoded = [data.decode('utf-8', errors='ignore').casefold(),
                   data.decode('utf-16le', errors='ignore').casefold(),
                   data[1:].decode('utf-16le', errors='ignore').casefold()]
    hits = []
    for label, value in patterns.items():
        variants = {value, value.replace('\\', '/'), value.replace('/', '\\')}
        if any(v.encode(encoding).lower() in lowered for v in variants for encoding in ['utf-8', 'utf-16le']) or any(v.casefold() in text for v in variants for text in decoded):
            hits.append(label)
    return hits

def scan_content(data: bytes, patterns: dict[str, str], package_path: str | None) -> list[str]:
    hits = find_sensitive(data, patterns)
    if not hits or not package_path:
        return hits
    expected = UPSTREAM_RUNNER_MEMBERS.get(package_path)
    if expected and hashlib.sha256(data).hexdigest() == expected:
        return [label for label in hits
                if patterns[label].replace('\\', '/').casefold() != HOSTED_RUNNER_PATTERNS.get(label)]
    return hits

def scan_zip(data: bytes, patterns: dict[str, str], label: str) -> list[dict]:
    hits = []
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        if len(archive.infolist()) > 100_000: raise ValueError('Archive entry limit')
        total = 0
        for entry in archive.infolist():
            if entry.is_dir(): continue
            total += entry.file_size
            if total > 1024**3 or entry.file_size > 256*1024**2: raise ValueError('Inspection size limit')
            with archive.open(entry) as stream: content = stream.read(256*1024**2 + 1)
            if len(content) > 256*1024**2: raise ValueError('Inspection stream limit')
            member = label + '/' + entry.filename
            found = sorted(set(scan_content(content, patterns, entry.filename)
                               + find_sensitive(member.encode('utf-8'), patterns)))
            if found: hits.append({'file': member, 'kinds': found})
            if entry.filename.lower().endswith('.zip'): hits += scan_zip(content, patterns, member)
    return hits

def scan_file(path: Path, patterns: dict[str, str], label: str,
              package_path: str | None = None) -> list[dict]:
    data = path.read_bytes()
    found = sorted(set(scan_content(data, patterns, package_path)
                       + find_sensitive(label.encode('utf-8'), patterns)))
    result = [{'file':label, 'kinds':found}] if found else []
    if path.suffix.lower() == '.zip': result += scan_zip(data, patterns, label)
    return result

def public_files(root: Path) -> list[Path]:
    value = subprocess.run(['git','ls-files','--cached','--others','--exclude-standard','-z'],cwd=root,check=True,capture_output=True).stdout
    return sorted({root/name.decode('utf-8') for name in value.split(b'\0') if name and (root/name.decode('utf-8')).is_file()})

def scan_installer(path: Path, patterns: dict[str, str]) -> list[dict]:
    tool = shutil.which('7z') or shutil.which('7zz') or shutil.which('7za')
    if not tool: raise RuntimeError('7-Zip-compatible CLI required for offline NSIS inspection')
    hits = scan_file(path, patterns, path.name)
    with tempfile.TemporaryDirectory(prefix='convertine-package-audit-') as tmp:
        result = subprocess.run([tool,'x','-y',f'-o{tmp}',str(path.resolve())],capture_output=True,timeout=120)
        if result.returncode: raise RuntimeError('NSIS extraction failed; gate cannot skip package contents')
        files = [p for p in Path(tmp).rglob('*') if p.is_file()]
        if not any(p.name == 'convertine.exe' for p in files): raise RuntimeError('NSIS payload EXE missing')
        for file in files:
            relative = file.relative_to(tmp).as_posix()
            hits += scan_file(file, patterns, path.name+'/'+relative, relative)
    return hits

def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument('--tree',action='store_true')
    parser.add_argument('--artifacts',action='store_true')
    parser.add_argument('--binaries',action='store_true')
    parser.add_argument('--installer',action='store_true')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    patterns = personal_patterns(root)
    hits = []; checked = 0
    if args.tree:
        for path in public_files(root):
            hits += scan_file(path, patterns, path.relative_to(root).as_posix()); checked += 1
    if args.artifacts or args.binaries or args.installer:
        base = root/'target/x86_64-pc-windows-msvc/release'
        if args.artifacts or args.binaries:
            for path in [root/'target/release/convertine.exe', base/'convertine.exe']:
                hits += scan_file(path, patterns, path.relative_to(root).as_posix()); checked += 1
        if args.artifacts or args.installer:
            version = project_version(root)
            if args.artifacts:
                hits += scan_file(root/f'target/portable/Convertine_{version}_windows-x64-portable.zip', patterns, 'portable.zip'); checked += 1
            hits += scan_installer(base/f'bundle/nsis/Convertine_{version}_x64-setup.exe', patterns); checked += 1
    if not (args.tree or args.artifacts or args.binaries or args.installer): parser.error('Select an inspection scope')
    print(json.dumps({'checked_roots':checked,'hits':hits,'PASS':not hits},indent=2))
    return 1 if hits else 0

if __name__ == '__main__': raise SystemExit(main())
