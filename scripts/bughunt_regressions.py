"""Review regressions through the real desktop UI and ordinary conversion IPC."""
import json,sys
from pathlib import Path
from gui_driver import Driver,ROOT,wait
sys.path.insert(0,str(ROOT/'.deps/python'))
from pypdf import PdfWriter,PdfReader
from PIL import Image
REPORT=ROOT/'.deps/reports/review-regressions'
with Driver(REPORT) as d:
 source=d.work/'three-pages.pdf';writer=PdfWriter()
 for size in [(100,100),(200,200),(300,300)]:writer.add_blank_page(*size)
 with source.open('wb') as f:writer.write(f)
 d.add([source]);wait(lambda:d.ex('return document.querySelector(\'[role=combobox][aria-label=\"Target format\"]\')?.textContent.includes(\"PDF\")'),'automatic PDF target')
 label=wait(lambda:d.ex('return [...document.querySelectorAll("input")].find(e=>(e.getAttribute("aria-label")||"").startsWith("Pages"))?.getAttribute("aria-label")'),'PDF pages')
 selector='input[aria-label='+json.dumps(label)+']'
 d.fill(selector,'2');d.nav(0);d.nav(1)
 assert d.ex('return document.querySelector(arguments[0]).value',selector)=='2','G4: hidden stale selection'
 d.click('.settings-panel .button.primary.full')
 job=wait(lambda:next(iter(d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['rows']),None),'job')
 result=d.finish(job['id']);assert len(PdfReader(result['output']).pages)==1
 d.nav(1);d.fill(selector,'bad')
 assert d.ex('return document.querySelector(".settings-panel .button.primary.full").disabled'),'invalid PDF is not disabled'
 png=d.work/'fresh.png';Image.new('RGB',(30,30)).save(png)
 d.text('Clear list');d.add([png]);d.choose('webp')
 assert not d.ex('return document.querySelector(".settings-panel .button.primary.full").disabled'),'F1: hidden PDF range disables images'
 bad=d.work/'unsupported.bin';bad.write_bytes(bytes([0,255,0,255]))
 d.add([bad]);d.choose('webp');d.text('Add to queue')
 wait(lambda:d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['counts'].get('done',0)>=2,'supported row conversion')
 assert '1 files skipped' in d.ex('return document.body.innerText'),'F2: visible skip count missing'
 d.shot('review-fixed')
 print('PASS G4/F1: controlled range/remount, invalid range reset; F2: supported subset and visible skip count',flush=True)
