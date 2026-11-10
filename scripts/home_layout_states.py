"""Fresh and successful Home states used by the full layout audit."""
import json
from pathlib import Path
import time
from gui_driver import Driver, wait
from PIL import Image


def audit_home_states(reports, widths, themes, checks):
    rows=[]
    with Driver(reports) as d:
        for stage in ['fresh','success']:
            if stage=='success':
                image=d.work/'Home sample.png'
                Image.new('RGB',(96,64),(80,135,170)).save(image)
                d.finish(d.enqueue([image],'jpeg'))
                d.nav(1);d.nav(0)
                wait(lambda:d.ex('return !!document.querySelector("[data-home-last]")'),'successful Home card')
                assert d.ex('return document.querySelectorAll(".recent-conversion button").length')==3
                assert d.ipc('home_data')['usage'][0]['count']==1
            else:
                assert not d.ex('return !!document.querySelector("[data-home-last],.home-frequency-grid")')
            for width in widths:
                delta=d.wd('GET','/window/rect')['width']-d.ex('return innerWidth')
                d.wd('POST','/window/rect',{'width':width+delta,'height':1000})
                for theme in themes:
                    d.ipc('appearance_set',{'patch':{'theme':theme}})
                    d.ex('window.dispatchEvent(new StorageEvent("storage",{key:"material-scheme"}))')
                    wait(lambda:d.ex('return document.documentElement.dataset.theme')==theme,'Home theme')
                    d.async_('const cb=arguments[arguments.length-1];document.fonts.ready.then(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>cb(true))))')
                    total,view=d.ex('const m=document.querySelector(".main main");return [m.scrollHeight,m.clientHeight]')
                    for index,y in enumerate(range(0,total,max(100,view-80))):
                        d.ex('document.querySelector(".main main").scrollTop=arguments[0]',y);time.sleep(.08)
                        row=d.ex(checks);row['name']=f'{width}-{theme}-home-{stage}-{index}'
                        assert row['width']==width,row
                        d.shot(row['name']);rows.append(row)
                        for issue in row['issues']:print(json.dumps({'state':row['name'],**issue},ensure_ascii=False),flush=True)
        (Path(reports)/'home-states.json').write_text(json.dumps(rows,ensure_ascii=False,indent=2),encoding='utf-8')
    return rows
