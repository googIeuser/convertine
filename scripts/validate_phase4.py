"""Run real Phase 4 gates with UTF-8 logs and explicit process exit codes."""
import sys
sys.stdout.reconfigure(encoding="utf-8")
import argparse
import json
from pathlib import Path
import subprocess
import time

root=Path(__file__).resolve().parent.parent
out=root/'.deps/reports/phase4/current';out.mkdir(parents=True,exist_ok=True)
# Windows cannot replace a test executable while another runner is launching it.
# Hold one repository-wide lock for checks, UI asset generation and packaging.
import msvcrt
(root/'.deps').mkdir(exist_ok=True)
_validation_lock=(root/'.deps/validation.lock').open('a+b')
if _validation_lock.tell()==0:_validation_lock.write(b'0');_validation_lock.flush()
_validation_lock.seek(0)
try:msvcrt.locking(_validation_lock.fileno(),msvcrt.LK_NBLCK,1)
except OSError:raise SystemExit('Another Phase 4 validation is active; run groups sequentially.')

groups={
 'rust': [('fmt',['cargo','fmt','--all','--','--check'],root),('clippy',['cargo','clippy','--workspace','--all-targets','--','-D','warnings'],root),('rust-tests',['cargo','test','--workspace','--','--nocapture'],root)],
 'ui': [('npm-install',['npm.cmd','install'],root/'ui'),('ui-build',['npm.cmd','run','build'],root/'ui'),('tsc',['npx.cmd','tsc','--noEmit'],root/'ui'),('vitest',['npm.cmd','test'],root/'ui'),('prettier',['npm.cmd','run','format:check'],root/'ui')],
 'cli': [('release-cli',['python','-X','utf8','scripts/release_build.py','cargo','build','--release','-p','convertine-cli'],root)],
 'pdfium': [('pdfium-temp',['python','-X','utf8','scripts/test_pdfium.py'],root)],
 'gui': [('gui-build',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-desktop.ps1','-DebugBuild','-NoBundle','-GuiSmoke'],root),('gui-smoke',['python','-X','utf8','scripts/gui_smoke.py'],root),('debug-normal',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-desktop.ps1','-DebugBuild','-NoBundle'],root)],
 'quick': [('quick-standalone',['python','-X','utf8','scripts/quick_smoke.py'],root)],
 'bundle': [('nsis',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-desktop.ps1'],root)],
 'perf': [('native-flags',['python','-X','utf8','scripts/check_native_flags.py'],root),('jxl-perf',['python','-X','utf8','scripts/perf_jxl.py','--label','phase4-final','--sizes','12','48','--guard'],root)],
 'office': [('office-temp',['python','-X','utf8','scripts/test_office.py'],root)],
 'throughput': [('batch-throughput',['cargo','run','--release','-p','convertine-core','--example','throughput'],root)],
 'stress': [('stress-build',['python','-X','utf8','scripts/release_build.py','cargo','build','--release','-p','convertine-core','--example','stress_queue'],root),('large-stress',['python','-X','utf8','scripts/stress_large.py'],root)],
 'portable': [('portable-zip',['powershell','-ExecutionPolicy','Bypass','-File','scripts/build-portable.ps1','-SkipBuild'],root)],
 'distribution': [('distribution-smoke',['python','-X','utf8','scripts/distribution_smoke.py'],root)],
 'gate': [('release-gate',['python','-X','utf8','scripts/release_gate.py','--tree','--artifacts'],root),('release-tools',['python','-X','utf8','scripts/test_release_tools.py'],root)],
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
