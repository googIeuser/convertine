"""Package already-built binaries; staging is an owned temporary directory."""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import tempfile
import zipfile
from release_support import project_version

root = Path(__file__).resolve().parent.parent
desktop = root/'target/x86_64-pc-windows-msvc/release/convertine.exe'
cli = root/'target/release/convertine.exe'
assert desktop.is_file() and cli.is_file(), 'Build both release binaries first'
subprocess.run([sys.executable,'-X','utf8',str(root/'scripts/release_gate.py'),'--binaries','--tree'],cwd=root,check=True)
subprocess.run([sys.executable,'-X','utf8',str(root/'scripts/licenses.py')],cwd=root,check=True)
subprocess.run([sys.executable,'-X','utf8',str(root/'scripts/collect_notices.py')],cwd=root,check=True)
output = root/f'target/portable/Convertine_{project_version(root)}_windows-x64-portable.zip'
output.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(prefix='convertine-portable-') as temporary:
    stage = Path(temporary)
    shutil.copy2(desktop, stage/'convertine.exe')
    (stage/'cli').mkdir()
    shutil.copy2(cli, stage/'cli/convertine.exe')
    shutil.copytree(root/'.deps/specialty', stage/'specialty')
    (stage/'portable.flag').touch()
    for name in ('LICENSE-MIT','LICENSE-APACHE','THIRD_PARTY.md','DEPENDENCY_LICENSES.md','README.md','README.tr.md'):
        shutil.copy2(root/name, stage/name)
    shutil.copytree(root/'LICENSES', stage/'LICENSES')
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for file in stage.rglob('*'):
            if file.is_file(): archive.write(file, file.relative_to(stage))
print(json.dumps({'portable':str(output),'bytes':output.stat().st_size}))
