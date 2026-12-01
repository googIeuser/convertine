"""Collect upstream license/copyright texts from local locked package sources.

Includes Windows build/test packages conservatively; it does not imply every
listed development package is shipped. No packages are downloaded by this step.
"""
from pathlib import Path
import json, os, re, shutil, tomllib, zipfile
root=Path(__file__).resolve().parent.parent
cache=Path(os.environ.get('CARGO_HOME', Path.home()/'.cargo'))/'registry/src'
directory=root/'LICENSES';directory.mkdir(exist_ok=True)
packages=set(re.findall(r'^\| ([\w-]+) v([^\s|]+)',(root/'DEPENDENCY_LICENSES.md').read_text(encoding='utf-8'),re.M))
def notices(base):
    return sorted(p for p in base.iterdir() if p.is_file() and p.name.lower().startswith(('license','licence','copying','notice','copyright','patents')) and p.stat().st_size<=1024*1024)
rust=['# Rust package notices','', 'Conservative Windows dependency graph, including build/test tools. Not every listed package is shipped.','']
missing=[];count=0
for name,version in sorted(packages):
    sources=list(cache.glob(f'*/{name}-{version}'))
    if not sources:continue
    source=sources[0];files=notices(source)
    metadata=tomllib.loads((source/'Cargo.toml').read_text(encoding='utf-8'))['package']
    extra=metadata.get('license-file')
    if extra:
        file=(source/extra).resolve()
        if file.is_file() and file.is_relative_to(source.resolve()) and file not in files:files.append(file)
    rust.extend([f'## {name} {version}',f'Declared license: {metadata.get("license","see license file")}',''])
    if not files:
        upstream=directory/'upstream'/f'{name}-{version}.txt'
        if upstream.exists():files=[upstream]
        elif name in ('libwebp-sys','selectors'):
            sources=directory/'sources';sources.mkdir(exist_ok=True)
            archive=sources/f'{name}-{version}-source.zip'
            with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
                for f in sorted(source.rglob('*')):
                    if not f.is_file() or f.name=='.cargo-ok':continue
                    relative=f.relative_to(source)
                    if name=='libwebp-sys' and relative.parts[0] not in ('src','Cargo.toml','Cargo.toml.orig','build.rs','README.md','.cargo_vcs_info.json'):continue
                    z.write(f,relative)
            rust.extend([f'Upstream declares {metadata.get("license")} in Cargo.toml and omits a standalone license file. Unmodified source and original notices are supplied at LICENSES/sources/'+archive.name+'.',f'Original repository: {metadata.get("repository","")}',''])
            if name=='libwebp-sys':
                mit=(root/'LICENSE-MIT').read_text(encoding='utf-8');rust.extend(['Standard MIT permission text (license declared by the upstream package):',mit[mit.index('Permission is hereby granted'):],''])
            else:rust.extend(['MPL-2.0 text: see LICENSES/MPL-2.0.txt; source supplied in the archive above.',''])
        else:missing.append(name+' '+version)
    for file in files:
        rust.extend([f'--- {file.name} ---',file.read_text(encoding='utf-8',errors='replace'),''])
    count+=len(files)
(directory/'RUST-NOTICES.txt').write_text('\n'.join(rust),encoding='utf-8')
lock=json.loads((root/'ui/package-lock.json').read_text(encoding='utf-8'))
npm=['# Frontend package notices','','Includes build tooling conservatively; only generated frontend assets are shipped.',''];npm_count=0
for path,info in sorted(lock['packages'].items()):
    if not path:continue
    source=root/'ui'/path
    if not source.is_dir():continue
    files=notices(source)
    if not files:continue
    npm.extend([f'## {path} {info.get("version","")}',''])
    for file in files:npm.extend([f'--- {file.name} ---',file.read_text(encoding='utf-8',errors='replace'),'']);npm_count+=1
(directory/'FRONTEND-NOTICES.txt').write_text('\n'.join(npm),encoding='utf-8')
shutil.copy2(root/'assets/fonts/OFL.txt',directory/'Noto-Sans-OFL.txt')
print(json.dumps({'rust_notice_files':count,'frontend_notice_files':npm_count,'rust_packages_without_root_notice':missing}))
