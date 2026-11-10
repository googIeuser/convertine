"""Run real Phase 2 gates with UTF-8 logs and explicit process exit codes."""
import argparse
import json
from pathlib import Path
import subprocess
import time

root=Path(__file__).resolve().parent.parent
out=root/'.deps/reports/phase2/current';out.mkdir(parents=True,exist_ok=True)
groups={
 'rust': [('fmt',['cargo','fmt','--all','--','--check'],root),('clippy',['cargo','clippy','--workspace','--all-targets','--','-D','warnings'],root),('rust-tests',['cargo','test','--workspace','--','--nocapture'],root)],
 'ui': [('npm-install',['npm.cmd','install'],root/'ui'),('ui-build',['npm.cmd','run','build'],root/'ui'),('tsc',['npx.cmd','tsc','--noEmit'],root/'ui'),('vitest',['npm.cmd','test'],root/'ui'),('prettier',['npm.cmd','run','format:check'],root/'ui')],
 'cli': [('release-cli',['python','-X','utf8','scripts/release_build.py','cargo','build','--release','-p','convertine-cli'],root)],
 'pdfium': [('pdfium-temp',['python','-X','utf8','scripts/test_pdfium.py'],root)],
 'gui': [('gui-build',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-desktop.ps1','-DebugBuild','-NoBundle','-GuiSmoke'],root),('gui-smoke',['python','-X','utf8','scripts/gui_smoke.py'],root),('debug-normal',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-desktop.ps1','-DebugBuild','-NoBundle'],root)],
 'bundle': [('nsis',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-desktop.ps1'],root)],
 'perf': [('native-flags',['python','-X','utf8','scripts/check_native_flags.py'],root),('jxl-perf',['python','-X','utf8','scripts/perf_jxl.py','--label','phase2-final','--sizes','12','48','--guard'],root)],
 'licenses': [('licenses',['python','-X','utf8','scripts/licenses.py'],root)],
}
p=argparse.ArgumentParser();p.add_argument('groups',nargs='+',choices=list(groups));args=p.parse_args()
for group in args.groups:
    for name,command,cwd in groups[group]:
        start=time.perf_counter();print(f'RUN {name}: {command}',flush=True)
        with (out/f'{name}.txt').open('w',encoding='utf-8') as log:
            result=subprocess.run(command,cwd=cwd,stdout=log,stderr=subprocess.STDOUT,encoding='utf-8')
        value={'name':name,'command':command,'cwd':str(cwd),'exit':result.returncode,'seconds':time.perf_counter()-start,'log':f'{name}.txt'}
        (out/f'{name}.json').write_text(json.dumps(value,indent=2),encoding='utf-8');print(json.dumps(value),flush=True)
        if result.returncode:
            print((out/f'{name}.txt').read_text(encoding='utf-8',errors='replace')[-10000:],flush=True);raise SystemExit(result.returncode)
