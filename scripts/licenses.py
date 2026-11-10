"""Record the exact Cargo.lock and npm-lock licenses, without contacting services."""
from pathlib import Path
import json
import os
import subprocess
import tomllib
from release_support import clean_cargo_package

root = Path(__file__).resolve().parent.parent
cache = Path(os.environ['USERPROFILE']) / '.cargo/registry/src'
rows = []
for p in tomllib.loads((root / 'Cargo.lock').read_text(encoding='utf-8'))['package']:
    if 'source' not in p:
        continue
    matches = list(cache.glob(f'*/{p["name"]}-{p["version"]}/Cargo.toml'))
    license_text = 'Source not downloaded (target-specific/optional); inspect before distribution'
    if matches:
        meta = tomllib.loads(matches[0].read_text(encoding='utf-8'))['package']
        license_text = meta.get('license', 'License file: ' + meta.get('license-file', 'UNKNOWN'))
    rows.append((p['name'], p['version'], license_text))
lines = ['# Locked dependency licenses', '', 'Generated locally from Cargo.lock and downloaded package manifests; includes optional/target-specific entries.', '', '| Rust package | Version | Declared license |', '|---|---|---|']
active = subprocess.run(['cargo','tree','--target','x86_64-pc-windows-msvc','--prefix','none','--format','{p}|{l}'], cwd=root, check=True, capture_output=True, text=True, encoding='utf-8').stdout
lines = ['# Dependency licenses', '', 'Windows dependency graph (including build/test tools), resolved directly by Cargo:', '', '| Package and version | Declared license |', '|---|---|']
for entry in sorted(set(active.splitlines())):
    if '|' in entry:
        package, lic = entry.split('|', 1)
        lines.append(f'| {clean_cargo_package(package)} | {lic.removesuffix(" (*)")} |')
lines += ['', '## Full lockfile (also contains inactive targets)', '', '| Rust package | Version | Declared license |', '|---|---|---|']
for name, ver, lic in rows:
    lines.append(f'| {name} | {ver} | {lic} |')
lines += ['', '| npm package | Version | Declared license |', '|---|---|---|']
lock = json.loads((root / 'ui/package-lock.json').read_text(encoding='utf-8'))
for name, package in lock['packages'].items():
    if name:
        lines.append(f'| {name.removeprefix("node_modules/")} | {package.get("version", "")} | {package.get("license", "See package license")} |')
(root / 'DEPENDENCY_LICENSES.md').write_text('\n'.join(lines) + '\n', encoding='utf-8')
print(f'Recorded {len(rows)} Rust entries and {len(lock["packages"])-1} npm entries')
