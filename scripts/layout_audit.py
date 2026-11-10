"""Audit real Convertine DOM geometry and save every state. Requires the smoke debug build.
Run: python -X utf8 scripts/layout_audit.py [--width 900] [--theme light]
No downloads, owner-profile changes, fake job rows or native-picker overrides.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from gui_driver import Driver, ROOT, wait
sys.path.insert(0, str(ROOT/'.deps/python'))
from PIL import Image

CHECKS = (ROOT/'scripts/layout_checks.js').read_text(encoding='utf-8')
parser = argparse.ArgumentParser()
parser.add_argument('--home-states-only', action='store_true')
parser.add_argument('--width', type=int, choices=[900,1200,1600], action='append')
parser.add_argument('--theme', choices=['light','dark'], action='append')
args = parser.parse_args()
REPORT = ROOT/'.deps/reports/layout-audit'
from home_layout_states import audit_home_states
results = audit_home_states(REPORT,args.width or [900,1200,1600],args.theme or ['light','dark'],CHECKS)
if args.home_states_only:
    previous=REPORT/'audit.json'
    existing=json.loads(previous.read_text(encoding='utf-8')) if previous.exists() else []
    names={r['name'] for r in results}
    combined=[r for r in existing if r['name'] not in names]+results
    previous.write_text(json.dumps(combined,ensure_ascii=False,indent=2),encoding='utf-8')
    violations=sum(len(r['issues']) for r in results)
    print(f'Home layout: {len(results)} screenshots, {violations} violations',flush=True)
    raise SystemExit(1 if violations else 0)

with Driver(REPORT) as d:
    images=[]
    for i in range(4):
        p=d.work/f'Colour study {i}.png'
        Image.effect_noise((320+i*40,240),35).convert('RGB').save(p)
        images.append(p)
    big=d.work/'Large master.png';Image.effect_noise((2048,2048),80).convert('RGB').save(big)
    preferences=d.ipc('preferences_get'); options=preferences['codec']
    profile={'name':'Audit custom profile','filters':['png'],'to':'webp','options':options,
             'output_dir':str(d.out),'naming':'{stem}','conflict':'rename','builtin':False}
    d.ipc('profile_save', {'profile':profile})
    watch=d.work/'Watched';watch.mkdir()
    rule={'id':0,'name':'Audit watched folder','folder':str(watch),'profile':profile['name'],'enabled':True}
    rule['id']=d.ipc('automation_save',{'rule':rule})
    shutil.copyfile(images[0],watch/'Çalışma ğüş.png')
    wait(lambda:d.ipc('automation_activity'),'watch activity',30)
    rule['enabled']=False;d.ipc('automation_save',{'rule':rule})
    d.add(images); d.choose('webp')
    d.text('Add to queue')
    wait(lambda:d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['counts'].get('done',0)>=4,'GUI conversions')
    pdf_id=d.enqueue(images[:2],'pdf');pdf_job=d.finish(pdf_id);pdf=Path(pdf_job['output'])
    d.finish(d.enqueue([d.work/'missing.png'],'jpeg'), 'failed')
    home=d.ipc('home_data'); assert len(home['usage'])>=2 and home['last']['job']['state']=='failed', home
    engines=d.ipc('engine_inventory');(REPORT/'engines.json').write_text(json.dumps(engines,indent=2),encoding='utf-8')
    ffmpeg=next((e.get('path') for e in engines if e['id']=='ffmpeg' and e.get('path')),None)
    if not ffmpeg:
        ffmpeg=shutil.which('ffmpeg')
    # EngineReport calls its resolved path 'location' on some revisions; fall back to winget's PATH.
    if not ffmpeg:
        candidates=list(Path(os.environ.get('LOCALAPPDATA','')) .glob('Microsoft/WinGet/Packages/*FFmpeg*/*/bin/ffmpeg.exe'))
        ffmpeg=str(candidates[0]) if candidates else None
    media=[]
    if ffmpeg:
        video=d.work/'Sample.mov';audio=d.work/'Sample.wav'
        subprocess.run([ffmpeg,'-y','-f','lavfi','-i','testsrc=size=320x240:rate=12','-f','lavfi','-i','sine=frequency=440','-t','2','-c:v','libx264','-pix_fmt','yuv420p','-c:a','aac',str(video)],check=True,capture_output=True)
        subprocess.run([ffmpeg,'-y','-f','lavfi','-i','sine=frequency=220','-t','2',str(audio)],check=True,capture_output=True)
        media=[video,audio]
    main=d.wd('GET','/window')
    def capture(name, scroll=True):
        d.async_('const cb=arguments[arguments.length-1];document.fonts.ready.then(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>cb(true))));')
        time.sleep(.15)
        positions=d.ex('const m=document.querySelector(".main main");return m?[m.clientHeight,m.scrollHeight]:[innerHeight,innerHeight]')
        steps=list(range(0,positions[1],max(100,positions[0]-80))) if scroll else [None]
        for index,y in enumerate(steps):
            if y is not None:d.ex('const m=document.querySelector(".main main");if(m)m.scrollTop=arguments[0]',y)
            time.sleep(.08)
            report=d.ex(CHECKS);assert report['width']==(520 if name=='quick-compact' else width), (name,width,report['width']);key=f'{width}-{theme}-{name}-{index}'
            d.shot(key);report['name']=key;results.append(report)
            for issue in report['issues']:print(json.dumps({'state':key,**issue},ensure_ascii=False),flush=True)
        (REPORT/'audit.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf-8')
        print(f'{width} {theme} {name}: {sum(len(r["issues"]) for r in results if r["name"].startswith(f"{width}-{theme}-{name}-"))} violations',flush=True)
    # Positive controls prevent a vacuous green audit. Remove the fixture before capture.
    fixture = """<div style="display:grid;gap:4px;width:120px">
      <section class="settings-card" style="height:80px;margin:0">First</section>
      <section class="settings-card" style="height:80px;margin:0">Second</section></div>
      <div><section class="settings-card" style="position:relative;width:100px;height:80px;margin:0">Third</section>
      <section class="settings-card" style="position:relative;margin-top:-40px;width:100px;height:80px">Fourth</section></div>
      <div class="settings-card" style="padding:0;width:30px;height:40px;overflow:hidden"><button style="width:100px">Clipped control</button></div>
      <p style="width:30px;white-space:nowrap;overflow:hidden">Overflowing text</p>
      <div style="position:relative;height:30px"><span style="position:absolute;top:0;left:0">Overlapping text</span><span style="position:absolute;top:0;left:0">Second text</span></div>"""
    d.ex('const e=document.createElement("div");e.id="audit-self-test";e.style.cssText="position:fixed;top:0;left:0;z-index:9999";e.innerHTML=arguments[0];document.body.append(e)',fixture)
    detected={i['kind'] for i in d.ex(CHECKS)['issues']}
    required={'sibling-intersection','card-gap-under-8','control-clipped-x','text-overflow','text-intersection','card-content-overflow'}
    assert required <= detected, ('audit positive controls missing', required-detected)
    d.ex('document.querySelector("#audit-self-test").remove()')
    for width in args.width or [900,1200,1600]:
      delta=d.wd('GET','/window/rect')['width']-d.ex('return innerWidth')
      d.wd('POST','/window/rect',{'width':width+delta,'height':1000})
      for theme in args.theme or ['light','dark']:
        d.ipc('appearance_set',{'patch':{'theme':theme,'jobs':1}})
        # Storage events are the real cross-window reload path.
        d.ex('window.dispatchEvent(new StorageEvent("storage",{key:"material-scheme",newValue:arguments[0]}))',theme)
        wait(lambda:d.ex('return document.documentElement.dataset.theme')==theme,'theme sync')
        d.nav(0);capture('home-history')
        d.nav(1);d.text('Clear list');capture('convert-empty')
        d.add(images)
        # Re-adding files deliberately no longer attaches an old job/preview.
        # Submit this selection through the real UI before auditing comparison.
        d.async_('const cb=arguments[arguments.length-1];requestAnimationFrame(()=>requestAnimationFrame(cb))')
        d.choose('webp')
        done_before=d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['counts'].get('done',0)
        d.text('Add to queue')
        wait(lambda:d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['counts'].get('done',0)>=done_before+len(images),'fresh selection outputs')
        d.nav(1);d.text(images[1].name,'.file-name');capture('convert-images')
        d.click('[role=combobox][aria-label="Target format"]');capture('target-menu',False)
        d.wd('POST','/actions',{'actions':[{'type':'key','id':'keyboard','actions':[{'type':'keyDown','value':'\ue00c'},{'type':'keyUp','value':'\ue00c'}]}]})
        d.click('.advanced-trigger');capture('convert-advanced')
        d.text('Measure sample');wait(lambda:d.ex('return !!document.querySelector(".settings-card table")'),'compression measurement',90);capture('compression-measured')
        wait(lambda:d.ex('return document.querySelectorAll(".preview-images img").length===2'),'before after previews')
        d.text('Comparison slider');capture('preview-slider')
        d.text('Clear list');d.add([pdf]);d.choose('pdf');capture('convert-pdf')
        if not d.ex('return document.querySelector(".advanced-trigger").dataset.state==="open"'):d.click('.advanced-trigger')
        capture('pdf-advanced')
        if media:
            d.text('Clear list');d.add([media[0]]);d.choose('mp4');d.click('.advanced-trigger') if d.ex('return document.querySelector(".advanced-trigger").dataset.state!=="open"') else None
            capture('convert-video')
            d.text('Clear list');d.add([media[1]]);d.choose('mp3');capture('convert-audio')
        d.nav(2)
        active=[d.enqueue([big],'jxl',{**options,'jxl_mode':'pixel_lossless','effort':8},d.out/f'{width}-{theme}-{i}') for i in range(3)]
        wait(lambda:d.ex('return !!document.querySelector(".progress-track")'),'running queue');capture('queue-running',False)
        d.ipc('queue_action',{'id':active[-1],'action':'pause'});capture('queue-paused',False)
        for job in active:
            try:d.ipc('queue_action',{'id':job,'action':'cancel'})
            except AssertionError:pass
        d.nav(3);capture('history-done-failed')
        history=d.ipc('queue_page',{'view':'history','offset':0,'limit':100})['rows']
        failed_index=next(i for i,r in enumerate(history) if r['state']=='failed')
        d.ex('document.querySelector(".virtual-list").scrollTop=arguments[0]',failed_index*72)
        time.sleep(.25);capture('history-results',False)
        d.nav(4);capture('profiles-custom')
        d.text('Export');d.text('Import preview');capture('profile-import-preview')
        d.wd('POST','/actions',{'actions':[{'type':'key','id':'keyboard','actions':[{'type':'keyDown','value':'\ue00c'},{'type':'keyUp','value':'\ue00c'}]}]})
        d.fill('textarea','{invalid json')
        d.text('Import preview');wait(lambda:d.ex('return !!document.querySelector(".error-banner")'),'error banner')
        capture('profile-error-banner');d.click('.error-banner button')
        d.nav(5);capture('automations-activity')
        d.nav(6);d.text('Show');wait(lambda:d.ex('return document.querySelectorAll("[data-engine]").length===5'),'engines shown');capture('settings-engines')
        d.text('Version info');capture('settings-versions')
        d.text('Show logs');capture('settings-logs')
        d.click('[aria-label="Keep subfolders when converting a folder"]');capture('settings-dirty')
        d.text('Save settings');wait(lambda:d.ex('return document.querySelector(".settings-footer button").disabled'),'saved settings');capture('settings-saved')
        button=d.ex('return [...document.querySelectorAll("[data-engine=pdfium] button")].find(e=>e.textContent.trim()==="Download managed engine")')
        if button:
            d.wd('POST',f'/element/{button["element-6066-11e4-a52e-4f735466cecf"]}/click',{})
            wait(lambda:d.ex('return document.querySelector(".engine-license")?.open'),'license dialog');capture('engine-dialog',False)
            d.click('.engine-license summary');capture('engine-dialog-expanded',False)
            d.text('Back','.engine-license button')
        d.ipc('quick_open',{'paths':[str(p) for p in images]})
        handles=wait(lambda:(h if len(h:=d.wd('GET','/window/handles'))>1 else None),'quick window')
        quick=next(h for h in handles if h!=main);d.wd('POST','/window',{'handle':quick})
        wait(lambda:d.ex('return !!document.querySelector(".quick-file")'),'quick files')
        # Quick's normal compact width is tested as well as each requested matrix width.
        compact_delta=d.wd('GET','/window/rect')['width']-d.ex('return innerWidth')
        d.wd('POST','/window/rect',{'width':520+compact_delta,'height':760})
        capture('quick-compact',False)
        delta=d.wd('GET','/window/rect')['width']-d.ex('return innerWidth')
        d.wd('POST','/window/rect',{'width':width+delta,'height':1000});capture('quick',False)
        d.click('[role=combobox]');capture('quick-menu',False)
        d.wd('POST','/actions',{'actions':[{'type':'key','id':'keyboard','actions':[{'type':'keyDown','value':'\ue00c'},{'type':'keyUp','value':'\ue00c'}]}]})
        d.ipc('plugin:window|close',{'label':'quick'});d.wd('POST','/window',{'handle':main})
    violations=sum(len(r['issues']) for r in results)
    print(f'Layout audit: {len(results)} screenshots, {violations} violations',flush=True)
    if violations:raise SystemExit(1)
    print('PASS',flush=True)
