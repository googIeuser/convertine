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

work=root/'.deps'/f'quick-smoke-{time.time_ns()}'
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
    wait(lambda:request('GET','/status'),'driver ready')
    a=fixture('standalone.png',32,24)
    value=request('POST','/session',{'capabilities':{'alwaysMatch':{'tauri:options':{'application':str(root/'target/x86_64-pc-windows-msvc/debug/convertine.exe'),'args':['--quick='+str(a)]}}}})
    session=value['sessionId'];wd('POST','/timeouts',{'script':30000,'implicit':0})
    def find_quick():
        for handle in wd('GET','/window/handles'):
            wd('POST','/window',{'handle':handle})
            if execute('return !!document.querySelector(".quick-panel")'):return handle
    wait(find_quick,'standalone quick panel')
    assert execute('return window.__CONVERTINE_SMOKE__===undefined'),'smoke hook present in normal build'
    assert ipc('plugin:window|is_visible',{'label':'main'}) is False
    assert ipc('plugin:window|is_visible',{'label':'quick'}) is True
    wait(lambda:execute('return !!document.querySelector(".quick-file")'),'file from command line')
    b=fixture('forwarded.png',20,16)
    forwarded=subprocess.run([str(root/'target/x86_64-pc-windows-msvc/debug/convertine.exe'),'--quick',str(b)],env=app_env,timeout=10,check=True,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    wait(lambda:execute('return document.querySelectorAll(".quick-file").length===2'),'single-instance forwarded selection')
    choose('WEBP');click_text('Hızlı dönüştür');job=done_job(0)
    wait(lambda: len(list((work/'Convertine Output').glob('*.webp')))==2,'both quick outputs')
    time.sleep(.5)
    wait(lambda:execute('return [...document.querySelectorAll(".quick-panel section p")].some(e=>e.textContent.includes("Tamamlandı")&&e.textContent.includes("100%"))'),'quick panel retains completed progress',seconds=8)
    settings=ipc('desktop_settings',{});assert settings['shortcut']=='' 
    ipc('shortcut_set',{'shortcut':'Control+Alt+Shift+F12'});assert ipc('desktop_settings',{})['shortcut']=='Control+Alt+Shift+F12'
    ipc('shortcut_set',{'shortcut':''});assert ipc('desktop_settings',{})['shortcut']==''
    ipc('plugin:window|close',{'label':'main'})
    wait(lambda:'quick' in ipc('lifecycle_state',{})['visible'],'closing hidden main keeps quick usable')
    subprocess.run([str(root/'target/x86_64-pc-windows-msvc/debug/convertine.exe')],env=app_env,timeout=10,check=True,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    wait(lambda:'main' in ipc('lifecycle_state',{})['visible'],'ordinary second launch reopens main')
    ipc('plugin:window|close',{'label':'main'})
    pid=ipc('lifecycle_state',{})['pid']
    def alive():
        import ctypes
        h=ctypes.windll.kernel32.OpenProcess(0x1000,False,pid)
        if not h:return False
        status=ctypes.c_ulong();ctypes.windll.kernel32.GetExitCodeProcess(h,ctypes.byref(status));ctypes.windll.kernel32.CloseHandle(h);return status.value==259
    # Keep real, expensive work queued while closing the final visible window.
    large=work/'pending-12mp.png'
    subprocess.run(['ffmpeg','-v','error','-f','lavfi','-i','testsrc2=size=4000x3000','-frames:v','1','-threads','1',str(large)],check=True,capture_output=True)
    pending_out=work/'pending-output'
    pending_ids=ipc('enqueue',{'requests':[{'inputs':[str(large)],'to':'jxl','output_dir':str(pending_out/str(i)),'options':{'lossless':True,'effort':7},'conflict':'rename'} for i in range(3)]})
    assert len(pending_ids)==3
    try:ipc('plugin:window|close',{'label':'quick'})
    except Exception:pass
    wait(lambda:ipc('lifecycle_state',{})['tray'] is True,'pending work keeps process in tray')
    assert alive()
    wait(lambda:not alive(),'queue drain exits without background features',seconds=90)
    import sqlite3
    with sqlite3.connect(work/'data/queue.sqlite') as database:
        states=[row[0] for row in database.execute('SELECT state FROM jobs WHERE id IN (?,?,?)',pending_ids)]
    assert states==['done']*3,states
    assert len(list(pending_out.rglob('*.jxl')))==3
    record('pending-last-window-drains',jobs=3,all_verified=True,exited_after_drain=True)
    record('PASS',normal_build_hook_absent=True,main_visible=False,quick_visible=True,single_instance_files=2,verified_outputs=2,shortcut_registered_then_disabled=True,last_window_exits=True,completed_progress_visible=True,second_launch_reopens=True,artifacts=str(work))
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
