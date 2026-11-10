"""All JXL modes and decode timings against generated fixtures, with stage traces."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

root=Path(__file__).resolve().parent.parent
p=argparse.ArgumentParser();p.add_argument('--label',default='round3-after');p.add_argument('--sizes',nargs='+',type=int,default=[12,48]);p.add_argument('--effort',type=int,default=7);p.add_argument('--guard',action='store_true');args=p.parse_args()
work=root/'.deps/perf';work.mkdir(parents=True,exist_ok=True);results=[]
exe=root/'target/release/convertine.exe'
def convert(source,target,label,extra=()):
    cmd=[str(exe),'convert',str(source),'--to',target,'--effort',str(args.effort),'--output',str(work/args.label/label),'--json',*extra]
    start=time.perf_counter();run=subprocess.run(cmd,capture_output=True,encoding='utf-8',env={**os.environ,'CONVERTINE_PROFILE':'1'})
    record={'case':label,'effort':args.effort,'seconds':time.perf_counter()-start,'exit':run.returncode,'stages':[json.loads(s[8:]) for s in run.stderr.splitlines() if s.startswith('PROFILE ')]}
    if run.returncode:record['stderr']=run.stderr
    else:record['result']=json.loads(run.stdout)
    results.append(record);print(json.dumps(record,ensure_ascii=False),flush=True)
    (work/f'{args.label}.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf-8')
    if run.returncode:raise RuntimeError(record)
    return Path(record['result']['output'])
for mp in args.sizes:
    jpg=work/f'{mp}mp.jpg';png=work/f'{mp}mp.png';size={12:'4000x3000',48:'8000x6000'}[mp]
    if not jpg.exists():subprocess.run(['ffmpeg','-hide_banner','-loglevel','error','-f','lavfi','-i',f'testsrc2=size={size}:rate=1','-frames:v','1','-q:v','2','-y',str(jpg)],check=True)
    if not png.exists():subprocess.run(['ffmpeg','-hide_banner','-loglevel','error','-i',str(jpg),'-frames:v','1','-y',str(png)],check=True)
    for mode in ['reconstruction','pixel-lossless','lossy']:
        jxl=convert(jpg,'jxl',f'{mp}-jpg-jxl-{mode}',['--jxl-mode',mode])
        convert(jxl,'png',f'{mp}-jxl-png-{mode}')
    for mode,extra in [('lossless',['--lossless']),('lossy',['--jxl-mode','lossy'])]:
        jxl=convert(png,'jxl',f'{mp}-png-jxl-{mode}',extra)
        convert(jxl,'png',f'{mp}-png-jxl-png-{mode}')
    for target in ['png','webp','pdf']:convert(jpg,target,f'{mp}-jpg-{target}')
if args.guard:
    for r in results:
        goal={'12-jpg-jxl-lossy':4,'12-jpg-jxl-pixel-lossless':8}.get(r['case'])
        if goal:assert r['seconds']<=goal,f"{r['case']} {r['seconds']:.3f}s > {goal}s"
