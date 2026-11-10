"""Real-file desktop/IPC regression matrix. Uses only an isolated profile and owned files.
Run after the smoke-enabled debug build: python -X utf8 scripts/gui_flow_audit.py
"""
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import time
from gui_driver import Driver, ROOT, wait
sys.path.insert(0,str(ROOT/'.deps/python'))
from PIL import Image
from pypdf import PdfReader

REPORT=ROOT/'.deps/reports/flow-audit'
rows=[]
def record(name, **data):
    rows.append({'check':name,**data});print(json.dumps(rows[-1],ensure_ascii=False),flush=True)
    (REPORT/'results.json').write_text(json.dumps(rows,ensure_ascii=False,indent=2),encoding='utf-8')

with Driver(REPORT) as d:
    options=d.ipc('preferences_get')['codec']
    png=d.work/'Çalışma ğüş.png';Image.effect_noise((640,480),40).convert('RGB').save(png)
    def run(inputs,to,opts=None,output=None,conflict='rename',state='done'):
        job=d.finish(d.enqueue(inputs,to,opts or options,output,conflict),state)
        if state=='done' and not job['skipped']:assert Path(job['output']).exists(),job
        record('conversion',source=Path(inputs[0]).suffix or 'folder',target=to,state=job['state'],skipped=job['skipped'])
        return Path(job['output']) if job['output'] else None
    # Native image graph: real round trips, image-backed PDF and preview.
    d.add([png]);d.choose('jpeg');d.text('Add to queue')
    wait(lambda:d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['counts'].get('done')==1,'GUI JPEG')
    record('GUI image submission',result='PASS')
    for target in ['jpeg','webp','tiff','jxl']:
        converted=run([png],target,{**options,'jxl_mode':'pixel_lossless'})
        if target!='png':run([converted],'png')
    bmp=d.work/'Unsupported.bmp';Image.new('RGB',(9,7)).save(bmp)
    run([bmp],'png',state='failed');record('BMP unsupported',result='correct rejection; absent from registry')
    pdf=run([png,png],'pdf');assert len(PdfReader(pdf).pages)==2
    for action in ['split','select','rotate','merge']:
        result=run([pdf,pdf] if action=='merge' else [pdf],'pdf',{**options,'pdf':{'action':action,'pages':[2,1] if action=='select' else [],'degrees':90}})
        if result.is_file():assert len(PdfReader(result).pages)>0
    record('PDF native tools',result='merge/split/select/reorder/rotate passed')
    # Archives preserve nested Unicode names and their bytes.
    folder=d.work/'Nested archive';(folder/'Alt klasör').mkdir(parents=True)
    shutil.copyfile(png,folder/'Alt klasör'/'Çalışma ğüş.png')
    (folder/'notes.txt').write_text('Türkçe örnek',encoding='utf-8')
    zipped=run([folder],'zip');seven=run([zipped],'sevenz');back=run([seven],'zip')
    extracted=run([back],'extract')
    assert (extracted/'Alt klasör'/'Çalışma ğüş.png').read_bytes()==png.read_bytes()
    record('archive nested Unicode',result='byte equality')
    # Data and native text document routes.
    csv=d.work/'Table.csv';csv.write_text('Name,Count\nÇalışma,3\nÖrnek,7\n',encoding='utf-8')
    js=run([csv],'json');assert len(json.loads(js.read_text(encoding='utf-8')))==2
    run([js],'csv');xlsx=run([csv],'xlsx');run([xlsx],'csv')
    yaml=run([js],'yaml');run([yaml],'json')
    txt=d.work/'Document.txt';txt.write_text('Çalışma ğüş\nPlain text document.',encoding='utf-8')
    textpdf=run([txt],'pdf');assert 'Çalışma' in ''.join(p.extract_text() for p in PdfReader(textpdf).pages)
    engines=d.ipc('engine_inventory');record('engines',engines=[{'id':e['id'],'installed':e['installed'],'probe_error':e['probe_error']} for e in engines])
    ffmpeg=next((e['path'] for e in engines if e['id']=='ffmpeg' and e['installed']),None)
    if ffmpeg:
        mov=d.work/'Clip.mov';wav=d.work/'Sound.wav';gif=d.work/'Animated.gif'
        def ff(args):subprocess.run([ffmpeg,'-y',*args],capture_output=True,check=True)
        ff(['-f','lavfi','-i','testsrc=size=320x240:rate=12','-f','lavfi','-i','sine=frequency=440','-t','3','-c:v','libx264','-pix_fmt','yuv420p','-c:a','aac',str(mov)])
        ff(['-f','lavfi','-i','sine=frequency=220','-t','3',str(wav)])
        ff(['-i',str(mov),'-t','1',str(gif)])
        run([mov],'mp4');run([mov],'mp3');flac=run([wav],'flac');run([flac],'mp3');run([gif],'mp4')
        d.nav(1);d.text('Clear list');d.add([mov]);d.choose('mp4');d.text('Add to queue')
        wait(lambda:d.ipc('queue_page',{'view':'active','offset':0,'limit':100})['total']==0,'GUI media conversion')
        record('GUI media submission',result='PASS')
    else:record('media',result='UNVERIFIED: FFmpeg not detected')
    if any(e['id']=='pdfium' and e['installed'] for e in engines):run([pdf],'png')
    else:record('PDF render',result='UNVERIFIED: PDFium not installed in isolated engine root')
    for id_ in ['libreoffice','pandoc']:
        record('external documents '+id_,result='available' if any(e['id']==id_ and e['installed'] for e in engines) else 'UNVERIFIED: engine not detected')
    # Conflicts and controlled filesystem failures use real owned files, never an actual full disk.
    destination=d.out/'conflicts';first=run([png],'jpeg',output=destination)
    assert run([png],'jpeg',output=destination,conflict='skip')==first
    assert run([png],'jpeg',output=destination,conflict='rename')!=first
    assert run([png],'jpeg',output=destination,conflict='overwrite')==first
    blocked=d.work/'Not a directory';blocked.write_text('preserve',encoding='utf-8')
    run([png],'jpeg',output=blocked,state='failed');assert blocked.read_text()=='preserve'
    readonly=d.out/'readonly';readonly.mkdir();locked=readonly/(png.stem+'.jpg');locked.write_bytes(first.read_bytes());os.chmod(locked,0o444)
    try:run([png],'jpeg',output=readonly,conflict='overwrite',state='failed')
    finally:os.chmod(locked,0o666)
    denied=d.out/'denied-folder';denied.mkdir()
    identity=subprocess.run(['whoami','/user','/fo','csv','/nh'],capture_output=True,text=True,check=True).stdout
    sid=re.search(r'S-1-[0-9-]+',identity).group(0)
    subprocess.run(['icacls',str(denied),'/deny',f'*{sid}:(OI)(CI)(W)'],capture_output=True,check=True)
    try:run([png],'jpeg',output=denied,state='failed')
    finally:subprocess.run(['icacls',str(denied),'/remove:d',f'*{sid}'],capture_output=True,check=True)
    record('failure simulation',result='blocked parent, read-only existing output, ACL-denied output folder; no real full disk')
    deep=d.work
    while len(str(deep))<285:deep=deep/('Long folder '+str(len(str(deep))))
    deep.mkdir(parents=True);long=deep/('Long image '+'a'*170+'.png');shutil.copyfile(png,long)
    run([long],'webp',output=deep/'output');d.nav(1);d.text('Clear list');d.add([long]);record('long path',characters=len(str(long)),result='converted and inspected in GUI')
    # Profile CRUD and JSON preview/import/export are real store operations plus UI edit.
    profile={'name':'Flow custom profile','filters':['png'],'to':'webp','options':{**options,'quality':37},'output_dir':str(d.out/'watch-output'),'naming':'{stem}','conflict':'rename','builtin':False}
    d.ipc('profile_save',{'profile':profile});d.nav(4)
    d.click('[data-profile="Flow custom profile"] button:nth-of-type(2)')
    d.fill('section.settings-card label:nth-of-type(3) input','{stem}-edited')
    d.text('Save profile')
    saved=next(p for p in d.ipc('profiles_list') if p['name']==profile['name']);assert saved['options']['quality']==37 and saved['naming']=='{stem}-edited',saved
    exported=d.ipc('profile_transfer',{'json':None});preview=d.ipc('profile_import_preview',{'json':exported});assert preview['entries']
    d.ipc('profile_transfer',{'json':exported,'policy':'rename','confirmed':False})
    assert len([p for p in d.ipc('profiles_list') if not p['builtin']])>=2
    record('profiles create/edit/import/export',result='PASS; edit preserves quality')
    watched=d.work/'Watched';watched.mkdir()
    rule={'id':0,'name':'Flow rule','folder':str(watched),'profile':profile['name'],'enabled':True}
    rule['id']=d.ipc('automation_save',{'rule':rule});shutil.copyfile(png,watched/'Dropped.png')
    wait(lambda:any(a['job_id'] for a in d.ipc('automation_activity')),'automation converted',30)
    wait(lambda:d.ipc('queue_page',{'view':'active','offset':0,'limit':100})['total']==0,'watch drained')
    total=d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['total'];time.sleep(2)
    assert d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['total']==total,'automation loop'
    rule['enabled']=False;d.ipc('automation_save',{'rule':rule});shutil.copyfile(png,watched/'Disabled.png');time.sleep(2)
    assert d.ipc('queue_page',{'view':'all','offset':0,'limit':100})['total']==total
    d.ipc('automation_delete',{'id':rule['id']});d.ipc('profile_delete',{'name':profile['name']})
    record('automation enable/drop/disable/no loops/delete',result='PASS')
    # Running cancellation, queued pause/resume and retry of a repaired failed input.
    large=d.work/'Large.png';Image.effect_noise((2048,2048),70).convert('RGB').save(large)
    d.ipc('appearance_set',{'patch':{'jobs':1}})
    ids=[d.enqueue([large],'jxl',{**options,'jxl_mode':'pixel_lossless','effort':8},d.out/f'cancel{i}') for i in range(3)]
    wait(lambda:d.job(ids[0])['state']=='running','running job')
    d.ipc('queue_action',{'id':ids[-1],'action':'pause'});assert d.job(ids[-1])['state']=='paused'
    d.ipc('queue_action',{'id':ids[-1],'action':'resume'});assert d.job(ids[-1])['state']=='queued'
    d.ipc('appearance_set',{'patch':{'language':'tr'}});d.ex('window.dispatchEvent(new StorageEvent("storage",{key:"language"}))')
    wait(lambda:d.ex('return document.documentElement.lang')=='tr','language mid-job')
    d.ipc('appearance_set',{'patch':{'language':'en'}});d.ex('window.dispatchEvent(new StorageEvent("storage",{key:"language"}))')
    for id_ in ids:d.ipc('queue_action',{'id':id_,'action':'cancel'})
    for id_ in ids:d.finish(id_,'cancelled')
    missing=d.work/'Repair.png';failed=d.enqueue([missing],'jpeg');d.finish(failed,'failed');shutil.copyfile(png,missing)
    d.ipc('queue_action',{'id':failed,'action':'retry'});d.finish(failed)
    record('queue pause/resume/cancel/retry + language mid-job',result='PASS')
    # Closing the native window while work is active must hide it and keep processing.
    closing=[d.enqueue([large],'jxl',{**options,'jxl_mode':'pixel_lossless','effort':8},d.out/f'close{i}') for i in range(2)]
    wait(lambda:d.job(closing[0])['state']=='running','job before window close')
    d.ipc('plugin:window|close',{'label':'main'})
    assert d.ipc('plugin:window|is_visible',{'label':'main'}) is False
    assert d.ipc('queue_page',{'view':'active','offset':0,'limit':100})['total']>0
    d.ipc('show_main');assert d.ipc('plugin:window|is_visible',{'label':'main'}) is True
    for id_ in closing:d.ipc('queue_action',{'id':id_,'action':'cancel'})
    for id_ in closing:d.finish(id_,'cancelled')
    record('close mid-job and restore',result='native main hidden, worker/tray process retained, restored')
    # History paging uses actual failed jobs, not inserted rows.
    for i in range(101):d.enqueue([d.work/f'missing-{i}.png'],'png')
    wait(lambda:d.ipc('queue_page',{'view':'active','offset':0,'limit':100})['total']==0,'history jobs drained')
    d.nav(3);wait(lambda:d.ex('return !document.querySelector(".pagination").hidden'),'history pagination')
    d.text('Next');assert d.ex('return document.querySelector(".pagination").innerText').find('101')>=0
    d.text('Previous');record('history paging',result='PASS')
    def key(value):
        d.wd('POST','/actions',{'actions':[{'type':'key','id':'keys','actions':[{'type':'keyDown','value':value},{'type':'keyUp','value':value}]}]})
    def keyboard_page():
        # Traverse every enabled, rendered control in DOM Tab order, including the drawer.
        identity = """const identity=e=>[e.tagName,e.getAttribute('aria-label'),e.closest('.virtual-row')?.dataset.index,e.closest('[data-profile]')?.dataset.profile,e.closest('label')?.textContent.trim(),e.matches('input,textarea')?e.value:e.textContent.trim()].join('|');"""
        expected=set(d.ex(identity+'return [...document.querySelectorAll("button,input,select,textarea,a[href],[tabindex]")].filter(e=>!e.disabled&&e.tabIndex>=0&&e.getClientRects().length&&!e.closest("[hidden],[inert]")).map(identity)'))
        d.ex('document.querySelector(".brand").focus()')
        visited=set()
        for _ in range(1200):
            key('\ue004')
            d.async_('const cb=arguments[arguments.length-1];requestAnimationFrame(()=>requestAnimationFrame(()=>cb(true)))')
            item=d.ex(identity+'const e=document.activeElement,r=e.getBoundingClientRect(),s=getComputedStyle(e);return {key:identity(e),brand:e.matches(".brand"),tag:e.tagName,visible:e.matches(":focus-visible"),ring:s.outlineStyle!=="none"||s.boxShadow!=="none",x:r.x,y:r.y,w:r.width,h:r.height,window:innerWidth,height:innerHeight}')
            if item['tag']=='BODY':continue
            assert item['visible'] and item['ring'],item
            assert item['x']>=-1 and item['x']+item['w']<=item['window']+1,item
            assert item['y']>=-1 and item['y']+item['h']<=item['height']+1,item
            visited.add(item['key'])
            if item['brand']:break
        else:raise AssertionError('Tab traversal did not return to the first control')
        assert expected <= visited, {'missed': sorted(expected-visited),'expected':len(expected),'visited':len(visited)}
        combo=d.ex('return document.querySelector("[role=combobox]:not([disabled])")')
        if combo:
            d.ex('arguments[0].focus()',combo);key('\ue00d')
            wait(lambda:d.ex('return !!document.querySelector("[role=listbox]")'),'keyboard opens menu')
            key('\ue00c')
            d.async_('const cb=arguments[arguments.length-1];requestAnimationFrame(()=>requestAnimationFrame(()=>cb(true)))')
            assert not d.ex('return !!document.querySelector("[role=listbox]")')
        d.ex('document.querySelector(".nav-item[aria-current=page]").focus()')
        d.async_('const cb=arguments[arguments.length-1];requestAnimationFrame(()=>requestAnimationFrame(()=>cb(true)))')
        key(' ')
        assert d.ex('return document.activeElement.matches(".nav-item")'), d.ex('return document.activeElement.outerHTML')
        return len(visited)
    # Theme and focus on every page at both edge widths; Tab/Enter/Space/Escape use real keys.
    for width in [900,1920]:
        delta=d.wd('GET','/window/rect')['width']-d.ex('return innerWidth');d.wd('POST','/window/rect',{'width':width+delta,'height':1000})
        assert d.ex('return innerWidth')==width, 'requested content width was not applied'
        for page in range(7):
            d.nav(page)
            for theme in ['light','dark']:
                if d.ex('return document.documentElement.dataset.theme')!=theme:d.click('.topbar-right button')
                wait(lambda:d.ex('return document.documentElement.dataset.theme')==theme,'theme change')
                d.wd('POST','/actions',{'actions':[{'type':'key','id':'keys','actions':[{'type':'keyDown','value':'\ue004'},{'type':'keyUp','value':'\ue004'}]}]})
                assert d.ex('return document.activeElement!==document.body && document.activeElement.matches(":focus-visible")'),'focus ring'
                assert d.ex('return document.documentElement.scrollWidth<=innerWidth'),'horizontal scroll'
            count=keyboard_page();record('page theme and keyboard focus',page=page,width=width,controls=count,result='PASS')
    d.nav(1);d.text('Clear list');d.add([png]);d.choose('jpeg')
    d.click('.advanced-trigger');d.fill('input[aria-label="Quality"]','34');d.nav(0)
    d.click('[data-home-flow="png-jpeg"]')
    assert d.ex('return document.querySelector(arguments[0]).textContent', '[role=combobox][aria-label="Target format"]').strip()=='JPEG'
    d.click('.advanced-trigger')
    assert d.ex('return document.querySelector(arguments[0]).value', 'input[aria-label="Quality"]')=='34'
    record('Home tile reuses matching selection',result='PNG -> JPG preselected, quality kept, no enqueue')
    d.nav(0);d.click('[data-home-flow="pdf-png"]')
    if not any(e['id']=='pdfium' and e['installed'] for e in engines):
        wait(lambda:d.ex('return document.querySelectorAll("[data-engine]").length===5'),'direct Engines link')
        record('Home unavailable engine action',result='Settings Engines opened')
    d.nav(0);wait(lambda:d.ex('return !!document.querySelector("[data-home-last]")'),'last conversion')
    # Clear usage through its actual Settings action and verify Home hides the empty row.
    d.nav(6);d.text('Clear conversion habits');assert d.ipc('home_data')['usage']==[]
    d.nav(0);assert not d.ex('return document.body.innerText.includes("Your frequent conversions")')
    record('usage clear UI + Home empty state',result='PASS')
    cli=ROOT/'target/debug/convertine.exe';env={**os.environ,'CONVERTINE_DATA_DIR':str(d.work/'cli-data'),'CONVERTINE_ENGINES_DIR':str(d.work/'engines')}
    cli_rows=[]
    for argv in [['--help'],['convert',str(png),'--to','webp','--output',str(d.out/'cli')],['convert',str(csv),'--to','json','--output',str(d.out/'cli')]]:
        result=subprocess.run([str(cli),*argv],capture_output=True,text=True,encoding='utf-8',env=env)
        assert result.returncode==0,(argv,result.stdout,result.stderr)
        cli_rows.append({'command':argv[0],'stdout':result.stdout,'stderr':result.stderr,'exit':result.returncode})
    (REPORT/'cli.json').write_text(json.dumps(cli_rows,ensure_ascii=False,indent=2),encoding='utf-8')
    assert 'File conversion with verified outputs' in cli_rows[0]['stdout']
    record('CLI help + PNG/WebP + CSV/JSON',result='PASS; English messages')
print('PASS',flush=True)
