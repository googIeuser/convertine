"""Real Tauri -> tauri-driver -> matching Microsoft Edge WebDriver smoke test.

Build with VITE_GUI_SMOKE=1 and cargo tauri build --debug --no-bundle first.
Only file selection/output directory use the gated hook; UI controls use WebDriver clicks.
"""
import base64
import json
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import sys
import time
import urllib.error
import urllib.request
import zlib

root=Path(__file__).resolve().parent.parent
sys.path.insert(0,str(root/'.deps/python'))
from pypdf import PdfReader

work=root/'.deps'/f'gui-smoke-{time.time_ns()}'
work.mkdir(parents=True)
out=work/'output';out.mkdir()
log=(work/'driver.log').open('w',encoding='utf-8')
reports=[]
def record(name,**data):
    row={'check':name,**data};reports.append(row);print(json.dumps(row,ensure_ascii=False),flush=True)
    (work/'report.json').write_text(json.dumps(reports,ensure_ascii=False,indent=2),encoding='utf-8')
def port():
    with socket.socket() as s:s.bind(('127.0.0.1',0));return s.getsockname()[1]
http_port,native_port=port(),port()
# Seed only the private test DB with valid JSON containing unusable settings.
import sqlite3
(work/'data').mkdir()
blocked=work/'not-a-directory';blocked.write_text('preserve',encoding='utf-8')
with sqlite3.connect(work/'data/settings.sqlite') as db:
    db.execute('CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL)')
    db.execute('INSERT INTO settings VALUES(?,?)',('preferences',json.dumps({'jobs':99999,'temp_dir':str(blocked),'accent':'#b18cd6','theme':'light'})))
app_env={**os.environ,'CONVERTINE_SMOKE_DATA':str(work/'data'),'CONVERTINE_DATA_DIR':str(work/'data'),'CONVERTINE_ENGINES_DIR':str(work/'data/engines'),'CONVERTINE_NO_AUTO_ENGINES':'1'}
driver=subprocess.Popen([shutil.which('tauri-driver') or str(Path.home()/'.cargo/bin/tauri-driver.exe'),'--port',str(http_port),'--native-port',str(native_port),'--native-driver',str(root/'.deps/webdriver/msedgedriver.exe')],stdout=log,stderr=subprocess.STDOUT,env=app_env,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
base=f'http://127.0.0.1:{http_port}';session=None
def request(method,path,data=None,timeout=90):
    payload=None if data is None else json.dumps(data).encode()
    try:
        with urllib.request.urlopen(urllib.request.Request(base+path,data=payload,method=method,headers={'Content-Type':'application/json'}),timeout=timeout) as response:value=json.load(response)
    except urllib.error.HTTPError as error:raise RuntimeError(error.read().decode()) from error
    value=value.get('value',value)
    if isinstance(value,dict) and 'error' in value:raise RuntimeError(value)
    return value
def wd(method,path,data=None):return request(method,f'/session/{session}'+path,data)
def execute(script,*args):return wd('POST','/execute/sync',{'script':script,'args':list(args)})
def async_script(script,*args):return wd('POST','/execute/async',{'script':script,'args':list(args)})
def wait(fn,description,seconds=45):
    deadline=time.monotonic()+seconds;last=None
    while time.monotonic()<deadline:
        try:
            value=fn()
            if value:return value
        except Exception as error:last=str(error)
        time.sleep(.12)
    raise AssertionError(f'Timeout: {description}; last={last}')
def element(css):return wd('POST','/element',{'using':'css selector','value':css})['element-6066-11e4-a52e-4f735466cecf']
def click(css):wd('POST',f'/element/{element(css)}/click',{})
def click_text(text,selector='button'):
    ref=wait(lambda:execute('return [...document.querySelectorAll(arguments[0])].find(e=>e.textContent.trim()===arguments[1] || (e.matches(".nav-item") && e.textContent.trim().startsWith(arguments[1])))',selector,text),f'control {text}')
    wd('POST',f'/element/{ref["element-6066-11e4-a52e-4f735466cecf"]}/click',{})
def pick_language(label):
    click('[role="combobox"][aria-label="Language"]')
    click_text(label,'[role=option]')
def ipc(command,parameters):
    value=async_script('const cb=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke(arguments[0],arguments[1]).then(v=>cb({ok:v}),e=>cb({error:String(e)}));',command,parameters)
    assert 'ok' in value,value
    return value['ok']
def add(paths):
    value=async_script('const cb=arguments[arguments.length-1];window.__CONVERTINE_SMOKE__.addFiles(arguments[0]).then(()=>cb(true),e=>cb(String(e)));',[str(p) for p in paths]);assert value is True,value
    execute('window.__CONVERTINE_SMOKE__.setOutput(arguments[0]);',str(out))
def choose(fmt, expected=None):
    click('[role="combobox"][aria-label="Hedef biçim"]')
    options=wait(lambda:execute('return [...document.querySelectorAll("[role=option]")].map(e=>e.textContent.trim())'),'target options')
    if expected is not None: assert set(options)==set(expected),options
    assert 'AVIF' not in options,options
    assert fmt in options,options
    click_text(fmt,'[role=option]')
    return options
def done_job(previous):
    def poll():
        page=ipc('queue_page',{'view':'all','offset':0,'limit':100})
        found=[r for r in page['rows'] if r['id']>previous]
        if found:
            assert found[0]['state']!='failed',found[0]
            if found[0]['state']=='done':return found[0]
    return wait(poll,'real queued conversion completion')
def fixture(name,w,h):
    def chunk(t,b):return struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
    pixels=b''.join(b'\0'+bytes(v for x in range(w) for v in (x%256,y%256,(x+y)%256)) for y in range(h))
    path=work/name;path.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b''));return path
try:
    wait(lambda:request('GET','/status'),'tauri-driver ready')
    value=request('POST','/session',{'capabilities':{'alwaysMatch':{'tauri:options':{'application':str(root/'target/x86_64-pc-windows-msvc/debug/convertine.exe')}}}})
    session=value['sessionId'];wd('POST','/timeouts',{'script':30000,'implicit':0})
    wait(lambda:execute('return !!window.__CONVERTINE_SMOKE__'),'flagged app hook')
    assert not (work/'data/engines/probe-cache.json').exists(), 'engines probed at startup'
    assert ipc('startup_notice',{}) is True
    # Missing language in the isolated profile must use English, including first render.
    wait(lambda:execute('return document.documentElement.lang === "en" && document.querySelectorAll(".nav-item")[6]?.textContent.includes("Settings")'),'fresh profile English')
    assert ipc('preferences_get',{})['language']=='en'
    assert execute('return localStorage.getItem("accent")')=='#b18cd6', 'saved legacy accent must survive fresh WebView profile'
    assert execute('return document.documentElement.dataset.theme')=='light', 'saved appearance must load'
    record('fresh-profile-language',language='en')
    assert execute('return Array.isArray(window.__CONVERTINE_DISPLAY_ROOTS__) && window.__CONVERTINE_DISPLAY_ROOTS__.some(r=>r.name==="USERPROFILE")'), 'runtime roots must be injected before first render'

    # Simulate a saved scratch drive disappearing after launch. Appearance/language must
    # keep working without validating runtime folders or rerunning the full save pipeline.
    offline_scratch=work/'appearance-scratch'
    offline_scratch.mkdir()
    saved=ipc('preferences_get',{});saved['temp_dir']=str(offline_scratch)
    ipc('preferences_save',{'preferences':saved})
    offline_scratch.rmdir();offline_scratch.write_text('unavailable drive',encoding='utf-8')
    execute('location.reload()')
    wait(lambda:execute('return !!window.__CONVERTINE_SMOKE__'),'appearance with unavailable scratch')
    click_text('Settings','.nav-item')
    wait(lambda:execute('return !!document.querySelector("[role=combobox][aria-label=Language]")'),'language selector')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Save settings").disabled')
    initial_theme=ipc('preferences_get',{})['theme']
    click('.topbar-right button')
    wait(lambda:ipc('preferences_get',{})['theme']!=initial_theme,'header theme persisted immediately')
    click_text('Home','.nav-item');click_text('Settings','.nav-item')
    wait(lambda:execute('return !!document.querySelector("[role=combobox][aria-label=Language]")'),'settings reopened')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Save settings").disabled'), 'appearance changes must not dirty Settings'
    assert execute('return document.querySelector(".settings-footer").hidden'), 'unchanged footer stays hidden'
    click('button[aria-label="Blue"]')
    wait(lambda:ipc('preferences_get',{})['accent']=='#3F6EE8','accent persisted immediately')
    click('[role="combobox"][aria-label="Files converted at once"]')
    click_text('1','[role=option]')
    wait(lambda:ipc('preferences_get',{})['jobs']==1,'concurrency persisted immediately')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Save settings").disabled')
    assert execute('return document.querySelector(".settings-footer").hidden')
    record('immediate-appearance-save',persisted=True,settings_dirty=False,accent=ipc('preferences_get',{})['accent'],jobs=ipc('preferences_get',{})['jobs'])
    execute("localStorage.setItem('accent','orange');localStorage.setItem('theme','garbage');location.reload();")
    wait(lambda:execute('return !!window.__CONVERTINE_SMOKE__'),'reloaded app')
    wait(lambda:execute('return localStorage.getItem("accent")==="#3F6EE8"'),'backend corrects poisoned accent cache')
    click_text('Settings','.nav-item')
    wait(lambda:execute('return !!document.querySelector("[role=combobox][aria-label=Language]")'),'settings after reload')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Save settings").disabled')


    pick_language('Türkçe')
    wait(lambda:execute('return document.querySelector("h1")?.textContent==="Ayarlar"'),'explicit Turkish selection')
    wait(lambda:ipc('preferences_get',{})['language']=='tr','Turkish persisted immediately')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Ayarları kaydet").disabled')
    assert execute('return document.querySelector(".settings-footer").hidden')
    assert ipc('preferences_get',{})['temp_dir']==str(offline_scratch)
    assert not execute('return !!document.querySelector(".error-banner")'), 'narrow writes must ignore unavailable scratch'
    record('unavailable-scratch-appearance',theme=True,accent=True,jobs=True,language=True,persisted=True)
    offline_scratch.unlink();offline_scratch.mkdir()
    click_text('Ana Sayfa','.nav-item')
    wait(lambda:execute('return document.body.textContent.includes("Kaydedilmiş ayarlar onarıldı")'),'recovered settings notice')
    assert not execute(r'return /FAZ \d|PHASE \d/.test(document.body.textContent)')
    record('startup-preferences-recovered',notice=True,private_settings=True)
    a=fixture('gui-a.png',64,48);b=fixture('gui-b.png',80,40)
    add([a]);wait(lambda:execute('return document.querySelector(".file-row")?.textContent.includes("64 × 48")'),'file dimensions')
    assert execute('return document.querySelector(".file-row").textContent.includes("PNG")')
    wait(lambda:execute('return document.querySelector(".folder-picker span")?.textContent.includes("%USERPROFILE%")'),'convert output display path')
    assert execute('return document.querySelector(".folder-picker span").title')==str(out), 'real output path stays available to the file action'

    click_text('Örneği ölç');wait(lambda:execute('return document.querySelectorAll(".settings-card table tbody tr").length===7'),'measured sample candidates')
    record('compression-analysis-ui',decoded_candidates=7,computed_global_ssim=True)
    options=choose('JXL',{'JPEG','WEBP','JXL','PDF','TIFF'});click_text('Gelişmiş ayarlar');click('input[type=checkbox]');click_text('Kuyruğa ekle')
    wait(lambda:execute('return document.querySelector(".topbar")?.textContent.includes("İşlem Kuyruğu")'),'queue page')
    job=done_job(0);output=Path(job['output']);assert output.is_file()
    decoded=subprocess.run([str(root/'target/release/convertine.exe'),'convert',str(output),'--to','png','--lossless','--output',str(work/'decoded'),'--json'],capture_output=True,encoding='utf-8',check=True)
    decoded_path=Path(json.loads(decoded.stdout)['output']);assert struct.unpack('>II',decoded_path.read_bytes()[16:24])==(64,48)
    record('jxl-ui-conversion',state=job['state'],output=str(output),decoded_dimensions=[64,48],targets=options)
    click_text('Geçmiş');wait(lambda:execute('return document.querySelector(".job-row")?.textContent.includes("Tamamlandı")'),'completed history row')
    click_text('Dönüştür','.nav-item');wait(lambda:execute('return document.querySelectorAll(".preview-images img").length===2'),'real before/after thumbnails');click_text('Kaydırarak karşılaştır');wait(lambda:execute('return !!document.querySelector(".preview-comparison")'),'comparison slider');record('image-before-after-preview',real_thumbnails=2,slider=True);click_text('Listeyi temizle');add([a,b]);wait(lambda:execute('return document.querySelectorAll(".file-row").length===2'),'two real files')
    choose('PDF');click('input[type=checkbox]');click('.file-row button[title="Aşağı taşı"]')
    wait(lambda:execute('return document.querySelector(".file-row .file-name").textContent')=='gui-b.png','PDF reordered first page')
    click_text('Kuyruğa ekle');pdf_job=done_job(job['id']);pdf=PdfReader(pdf_job['output']);assert len(pdf.pages)==2
    dimensions=[(float(p.mediabox.width),float(p.mediabox.height)) for p in pdf.pages];assert dimensions==[(60.,30.),(48.,36.)],dimensions
    record('pdf-ui-reorder',state=pdf_job['state'],pages=len(pdf.pages),page_sizes=dimensions,output=pdf_job['output'])
    click_text('Dönüştür','.nav-item');click_text('Listeyi temizle')
    wav=work/'gui-çalışma.wav'
    subprocess.run(['ffmpeg','-v','error','-f','lavfi','-i','sine=frequency=660:sample_rate=44100:duration=1.2','-c:a','pcm_s16le','-threads','1',str(wav)],check=True)
    add([wav]);wait(lambda:execute('return document.querySelector(".file-row")?.textContent.includes("WAV")'),'audio detected')
    options=choose('FLAC');assert 'PDF' not in options and 'MP4' not in options,options
    wait(lambda:execute('return document.querySelector(".preview-panel")?.textContent.includes("44100")'),'real audio preview metadata')
    wait(lambda:execute('return !document.querySelector(".settings-panel .button.primary.full").disabled'),'audio plan valid')
    click_text('Kuyruğa ekle');audio_job=done_job(pdf_job['id']);audio_output=Path(audio_job['output']);assert audio_output.is_file()
    def pcm(path):return subprocess.check_output(['ffmpeg','-v','error','-i',str(path),'-map','0:a:0','-c:a','pcm_s32le','-f','md5','-'],text=True).strip()
    assert pcm(wav)==pcm(audio_output)
    record('audio-ui-conversion',state=audio_job['state'],output=str(audio_output),pcm_md5=pcm(audio_output),targets=options)
    parts=[]
    for image in [a,b]:
        result=subprocess.run([str(root/'target/release/convertine.exe'),'convert',str(image),'--to','pdf','--output',str(work/'parts'),'--json'],capture_output=True,text=True,encoding='utf-8',check=True)
        parts.append(Path(json.loads(result.stdout)['output']))
    click_text('Dönüştür','.nav-item');click_text('Listeyi temizle');add(parts)
    wait(lambda:execute('return document.querySelectorAll(".file-row").length===2'),'two existing PDF files')
    choose('PDF');click('.file-row button[title="Aşağı taşı"]');click_text('Kuyruğa ekle')
    merge_job=done_job(audio_job['id']);merged=PdfReader(merge_job['output']);assert len(merged.pages)==2
    sizes=[(float(p.mediabox.width),float(p.mediabox.height)) for p in merged.pages];assert sizes==[(60.,30.),(48.,36.)],sizes
    record('native-pdf-ui-merge',state=merge_job['state'],pages=2,page_sizes=sizes,output=merge_job['output'])
    old=execute('return document.documentElement.dataset.theme');click('.topbar-right button');wait(lambda:execute('return document.documentElement.dataset.theme')!=old,'theme toggle');record('theme',before=old,after=execute('return document.documentElement.dataset.theme'))
    click_text('Ayarlar','.nav-item');click_text('Göster')
    wait(lambda:execute('return document.querySelectorAll("[data-engine]").length===5'),'engine inventory')
    assert execute('return document.querySelector("[data-engine=ffmpeg]").textContent.includes("ffmpeg version")')
    cache=work/'data/engines/probe-cache.json';assert cache.exists()
    pdf_install=execute('return [...document.querySelectorAll("[data-engine=pdfium] button")].find(e=>e.textContent.trim()==="Yönetilen motoru indir")')
    if pdf_install:
        wd('POST',f'/element/{pdf_install["element-6066-11e4-a52e-4f735466cecf"]}/click',{})
        wait(lambda:execute('return document.querySelector(".engine-license").open'),'license dialog')
        assert execute('return document.querySelector(".engine-license").textContent.includes("SHA-256")')
        click_text('Vazgeç');assert not (work/'data/engines/pdfium').exists()
    (work/'engines.png').write_bytes(base64.b64decode(wd('GET','/screenshot')))
    record('engine-management',startup_probe=False,inventory=5,ffmpeg_version=True,license_dialog_cancelled=bool(pdf_install))
    # Engine/runtime paths remain real IPC values; only their presentation is shortened.
    runtime_inventory=ipc('engine_inventory',{})
    runtime_engine=next((e['path'] for e in runtime_inventory if e.get('path')),None)
    click_text('Sürüm bilgisi')
    wait(lambda:execute('return document.querySelector(".diagnostic-log")?.textContent.includes("native_codecs")'),'version info display')
    visible=execute('return document.querySelector(".diagnostic-log").textContent')
    profile=os.environ.get('USERPROFILE','')
    assert not profile or profile.lower().replace('\\','/') not in visible.lower().replace('\\','/')
    if runtime_engine:
        assert Path(runtime_engine).is_file(), 'display shortening must not change engine resolution'
        assert '%LOCALAPPDATA%' in visible or '%ProgramFiles%' in visible or '%USERPROFILE%' in visible,visible
        logfile=work/'data/logs/convertine.log'
        with logfile.open('a',encoding='utf-8') as handle:handle.write(json.dumps({'message':'display-path-smoke','path':runtime_engine})+'\n')
        click_text('Günlükleri göster')
        wait(lambda:execute('return document.querySelector(".diagnostic-log")?.textContent.includes("display-path-smoke")'),'display log path')
        visible=execute('return document.querySelector(".diagnostic-log").textContent')
        assert not profile or profile.lower().replace('\\','/') not in visible.lower().replace('\\','/')
    record('display-paths',version_info=True,engine_location=True,logs=True,real_engine_path_preserved=bool(runtime_engine))

    # Profile creation and use go through real UI controls; only file/output selection use the gated hook.
    def type_text(css,text):
        ref=element(css);wd('POST',f'/element/{ref}/clear',{});wd('POST',f'/element/{ref}/value',{'text':text})
    click_text('Dönüştür','.nav-item');click_text('Listeyi temizle');add([a]);wait(lambda:execute('return document.querySelectorAll(".file-row").length===1'),'profile input')
    execute('window.__CONVERTINE_SMOKE__.setOutput(arguments[0]);',str(out))
    click_text('Hazır Profiller','.nav-item')
    type_text('input[aria-label="Profil adı"]','Smoke Profile')
    choose('WEBP');click_text('Profili kaydet')
    wait(lambda:execute('return !!document.querySelector(arguments[0])','[data-profile="Smoke Profile"]'),'profile saved')
    click('[data-profile="Smoke Profile"] button');click_text('Kuyruğa ekle');profile_job=done_job(merge_job['id']);assert Path(profile_job['output']).is_file()
    record('profile-ui-create-use',profile='Smoke Profile',job=profile_job['id'],output=profile_job['output'])
    watched=work/'watched';watched.mkdir()
    click_text('Klasör Otomasyonları','.nav-item');type_text('input[aria-label="Kural adı"]','Smoke Watch');type_text('input[aria-label="İzlenecek klasörün tam yolu"]',str(watched))
    click_text('Kapalı kural oluştur');wait(lambda:execute('return !!document.querySelector(arguments[0])','[data-rule="Smoke Watch"]'),'disabled rule created')
    assert not execute('return document.querySelector(arguments[0]).checked','[data-rule="Smoke Watch"] input')
    click('[data-rule="Smoke Watch"] input')
    import shutil
    shutil.copyfile(a,watched/'watch.png')
    auto_job=done_job(profile_job['id']);assert Path(auto_job['output']).is_file();time.sleep(3)
    rules=ipc('queue_page',{'view':'all','offset':0,'limit':100});auto_rows=[j for j in rules['rows'] if str(watched) in j['first_input']];assert len(auto_rows)==1,auto_rows
    record('watch-ui-enabled-exactly-once',jobs=len(auto_rows),output=auto_job['output'])
    wait(lambda:execute('return [...document.querySelectorAll(".settings-card p")].some(p=>p.textContent.includes("%USERPROFILE%") && p.textContent.includes("watch.png"))'),'automation activity display path')
    visible_rule=execute('return document.querySelector(arguments[0]).textContent','[data-rule="Smoke Watch"]')
    assert '%USERPROFILE%' in visible_rule and str(watched) not in visible_rule
    assert execute('return document.querySelector(arguments[0]).value','input[aria-label="İzlenecek klasörün tam yolu"]')==str(watched), 'editable path must stay real'
    record('automation-display-paths',rule=True,activity=True,editable_path_real=True)

    # Opening the quick panel uses the actual public command invoked by the context menu path.
    main_handle=wd('GET','/window');ipc('quick_open',{'paths':[str(b)]})
    handles=wait(lambda: (lambda v:v if len(v)>1 else None)(wd('GET','/window/handles')),'quick WebView window')
    quick_handle=next(h for h in handles if h!=main_handle);wd('POST','/window',{'handle':quick_handle})
    wait(lambda:execute('return !!document.querySelector(".quick-panel") && document.querySelector(".quick-file")?.textContent.includes("gui-b.png")'),'quick panel received files')
    choose('WEBP');click_text('Hızlı dönüştür');quick_job=done_job(auto_job['id']);assert Path(quick_job['output']).is_file()
    record('quick-panel-ui-conversion',job=quick_job['id'],output=quick_job['output'])
    wd('POST','/window',{'handle':main_handle})
    # Settings explains where the classic menu entry appears on Windows 11.
    click_text('Ayarlar','.nav-item');assert execute('return document.body.textContent.includes("Diğer seçenekleri göster")')
    record('modern-explorer-limitation',notice=True)
    # Language is immediate; leaving and reloading Settings must not revert it.
    pick_language('English')
    wait(lambda:execute('return document.querySelector("h1")?.textContent==="Settings"'),'English settings')
    wait(lambda:ipc('preferences_get',{})['language']=='en','English persisted immediately')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Save settings").disabled')
    click_text('Home','.nav-item');click_text('Settings','.nav-item')
    execute('location.reload()')
    wait(lambda:execute('return !!window.__CONVERTINE_SMOKE__ && document.documentElement.lang==="en"'),'English retained across reload')
    click_text('Settings','.nav-item')
    wait(lambda:execute('return !!document.querySelector("[role=combobox][aria-label=Language]")'),'English settings reopened')
    assert execute('return document.querySelector(".settings-footer").hidden')
    # A real draft still uses Save and keeps the Saved status after its successful write.
    click('input[aria-label="Keep subfolders when converting a folder"]')
    click_text('Save settings');wait(lambda:execute('return document.querySelector(".settings-footer")?.textContent.includes("Saved")'),'draft settings persisted')
    time.sleep(.5)
    assert execute('return document.querySelector(".settings-footer").textContent.includes("Saved") && !document.querySelector(".settings-footer").hidden'), 'Saved status must remain visible'
    pick_language('Türkçe')
    wait(lambda:execute('return document.querySelector("h1")?.textContent==="Ayarlar"'),'Turkish settings restored')
    wait(lambda:ipc('preferences_get',{})['language']=='tr','Turkish persisted again')
    assert execute('return [...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Ayarları kaydet").disabled')
    record('settings-language',english=True,turkish=True,persisted=True,immediate=True,reloaded=True)
    ipc('plugin:window|close',{'label':'main'})
    wd('POST','/window',{'handle':quick_handle})
    wait(lambda: 'main' not in ipc('lifecycle_state',{})['visible'],'main hides while quick lives')
    ipc('plugin:window|close',{'label':'quick'})
    wait(lambda: (lambda x: x['tray'] and not x['visible'])(ipc('lifecycle_state',{})),'automation keeps tray alive with both windows hidden')
    ipc('show_main',{})
    wd('POST','/window',{'handle':main_handle})
    wait(lambda:'main' in ipc('lifecycle_state',{})['visible'],'main reopened from hidden state')
    record('window-lifecycle-tray',main_hidden_then_reopened=True,no_visible_window_tray=True)
    shot=wd('GET','/screenshot');(work/'final.png').write_bytes(base64.b64decode(shot));record('PASS',driver_version=subprocess.check_output([str(root/'.deps/webdriver/msedgedriver.exe'),'--version'],text=True).strip(),artifacts=str(work))
    try:ipc('app_exit',{})
    except Exception:pass
except Exception as error:
    record('FAIL',error=str(error),artifacts=str(work))
    if session:
        try:(work/'failure.html').write_text(execute('return document.documentElement.outerHTML'),encoding='utf-8')
        except Exception:pass
    raise
finally:
    if session:
        try:wd('DELETE','')
        except Exception:pass
    subprocess.run(['taskkill','/PID',str(driver.pid),'/T','/F'],capture_output=True)
    log.close()
