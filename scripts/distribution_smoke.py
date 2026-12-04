"""Explicit installer/portable E2E; unit tests never use these real product keys.

Refuses to replace an existing installation. Preexisting Convertine-only menu
preferences and shortcuts are backed up in memory/TEMP and restored afterwards.
Application data is isolated using CONVERTINE_DATA_DIR for the installed smoke.
"""
from pathlib import Path
from release_support import project_version
import ctypes
import base64, json, os, shutil, socket, subprocess, sys, tempfile, time, urllib.request, urllib.error, winreg, zipfile
root=Path(__file__).resolve().parent.parent
sys.path.insert(0,str(root/'.deps/python'))
import psutil
out=root/'.deps/reports/phase4/current';out.mkdir(parents=True,exist_ok=True)
version=project_version(root)
installer=root/f'target/x86_64-pc-windows-msvc/release/bundle/nsis/Convertine_{version}_x64-setup.exe'
portable=root/f'target/portable/Convertine_{version}_windows-x64-portable.zip'
uninstall_key=r'Software\Microsoft\Windows\CurrentVersion\Uninstall\Convertine'
keys=[r'Software\Classes\*\shell\Convertine',r'Software\ConvertineDesktop',r'Software\Convertine\Convertine',uninstall_key]

def startup_value():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Run') as key:
            return winreg.QueryValueEx(key,'Convertine')
    except FileNotFoundError:return None
def snapshot(path):
    try:key=winreg.OpenKey(winreg.HKEY_CURRENT_USER,path)
    except FileNotFoundError:return None
    with key:
        values=[];children={};i=0
        while True:
            try:values.append(winreg.EnumValue(key,i));i+=1
            except OSError:break
        i=0
        while True:
            try:name=winreg.EnumKey(key,i);children[name]=snapshot(path+'\\'+name);i+=1
            except OSError:break
        return values,children
def restore(path,value):
    if value is None:return
    values,children=value
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER,path) as key:
        for name,data,kind in values:winreg.SetValueEx(key,name,0,kind,data)
    for name,child in children.items():restore(path+'\\'+name,child)
assert snapshot(uninstall_key) is None,'Existing Convertine installation detected: refusing to replace it'
before={key:snapshot(key) for key in keys}
assert all(v is None for v in before.values()), 'Existing Convertine keys detected; refusing to touch user settings'
assert startup_value() is None, 'Existing Convertine startup setting detected; refusing to touch user settings'
results=[]
def record(name,**data):
    value={'check':name,**data};results.append(value);print(json.dumps(value),flush=True)
    (out/'distribution-report.json').write_text(json.dumps(results,indent=2),encoding='utf-8')
def wait(fn,seconds=40):
    end=time.monotonic()+seconds;last=None
    while time.monotonic()<end:
        try:
            value=fn()
            if value:return value
        except Exception as e:last=e
        time.sleep(.1)
    raise AssertionError(f'Timeout: {last}')
def port():
    with socket.socket() as s:s.bind(('127.0.0.1',0));return s.getsockname()[1]
def desktop_smoke(exe,env,expected_portable,report_folder):
    http,native=port(),port();base=f'http://127.0.0.1:{http}';session=None
    with (report_folder/'driver.log').open('w',encoding='utf-8') as log:
        driver=subprocess.Popen([shutil.which('tauri-driver') or str(Path.home()/'.cargo/bin/tauri-driver.exe'),'--port',str(http),'--native-port',str(native),'--native-driver',str(root/'.deps/webdriver/msedgedriver.exe')],env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
        def request(method,path,data=None):
            payload=None if data is None else json.dumps(data).encode()
            try:
                with urllib.request.urlopen(urllib.request.Request(base+path,data=payload,method=method,headers={'Content-Type':'application/json'}),timeout=30) as r:value=json.load(r).get('value')
            except urllib.error.HTTPError as e:raise RuntimeError(e.read().decode()) from e
            if isinstance(value,dict) and 'error' in value:raise RuntimeError(value)
            return value
        try:
            wait(lambda:request('GET','/status'))
            session=request('POST','/session',{'capabilities':{'alwaysMatch':{'tauri:options':{'application':str(exe)}}}})['sessionId']
            def execute(script):return request('POST',f'/session/{session}/execute/sync',{'script':script,'args':[]})
            wait(lambda:execute('return !!document.querySelector(".shell")'))
            assert execute('return window.__CONVERTINE_SMOKE__===undefined')
            value=request('POST',f'/session/{session}/execute/async',{'script':"const cb=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke('diagnostics').then(cb,e=>cb({error:String(e)}))",'args':[]})
            assert value.get('portable') is expected_portable,value
            assert execute('return document.body.textContent.includes("Convertine")')
            if not expected_portable:
                def call(command,arguments):
                    return request('POST',f'/session/{session}/execute/async',{'script':"const cb=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke(arguments[0],arguments[1]).then(cb,e=>cb({error:String(e)}))",'args':[command,arguments]})
                preferences=call('preferences_get',{})
                for language,label in [('en','Convert with Convertine'),('tr','Convertine ile dönüştür')]:
                    preferences['language']=language
                    saved=call('preferences_save',{'preferences':preferences})
                    assert not isinstance(saved,dict) or 'error' not in saved,saved
                    with winreg.OpenKey(winreg.HKEY_CURRENT_USER,keys[0]) as key:
                        assert winreg.QueryValueEx(key,'')[0]==label
                record('explorer-menu-language',english=True,turkish=True,updated_on_save=True)
            report=report_folder/'local-report.zip'
            if report.exists():report.unlink()
            response=request('POST',f'/session/{session}/execute/async',{'script':"const cb=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke('error_report',{output:arguments[0],includePaths:false}).then(v=>cb({ok:true}),e=>cb({error:String(e)}))",'args':[str(report)]})
            assert response.get('ok'),response
            with zipfile.ZipFile(report) as archive:
                assert 'system.json' in archive.namelist()
                assert all(name=='system.json' or name.startswith('logs/') for name in archive.namelist())
                payload='\n'.join(archive.read(name).decode('utf-8') for name in archive.namelist())
                assert str(exe.parent) not in payload and str(report_folder) not in payload
            record('local-error-report',release_runtime=True,zip_reopened=True,personal_paths_redacted=True)
            image=request('GET',f'/session/{session}/screenshot')
            (report_folder/'installed.png').write_bytes(base64.b64decode(image))
            record('portable-desktop' if expected_portable else 'installed-desktop',release_exe_launched=True,visible_ui=True,no_smoke_hook=True,portable=value['portable'],native_codecs=value['native_codecs'])
            try:request('POST',f'/session/{session}/execute/async',{'script':"const cb=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke('app_exit').then(cb,e=>cb(String(e)))",'args':[]})
            except Exception:pass
        finally:
            if session:
                try:request('DELETE',f'/session/{session}')
                except Exception:pass
            subprocess.run(['taskkill','/PID',str(driver.pid),'/T','/F'],capture_output=True)
def uninstall(folder):
    subprocess.run([str(folder/'uninstall.exe'),'/S'],check=True,timeout=60)
    wait(lambda:not (folder/'convertine.exe').exists())
    wait(lambda:not folder.exists() or not list(folder.iterdir()))
    # NSIS re-executes its uninstaller from TEMP. Its launcher can return before
    # the child removes registry entries, after the application files are gone.
    wait(lambda:all(snapshot(k) is None for k in keys) and startup_value() is None)
    assert all(snapshot(k) is None for k in keys),[(k,snapshot(k) is None) for k in keys]
    record('silent-uninstall',application_files_gone=True,all_convertine_keys_gone=True)

def native_profile_smoke(exe,env,data):
    """Check actual WebView2 argv outside WebDriver's automation environment."""
    process=subprocess.Popen([str(exe)],env=env,cwd=exe.parent)
    try:
        expected=os.path.normcase(str((data/'webview2').resolve()))
        def private_profile():
            profiles=[]
            for child in psutil.Process(process.pid).children(recursive=True):
                try:
                    if child.name().lower()=='msedgewebview2.exe':
                        profiles += [arg.split('=',1)[1] for arg in child.cmdline() if arg.startswith('--user-data-dir=')]
                except psutil.NoSuchProcess:pass
            if not profiles:return False
            assert all(os.path.commonpath([expected,os.path.normcase(path)])==expected for path in profiles),profiles
            return True
        wait(private_profile)
        assert (data/'webview2/EBWebView').is_dir()
        record('portable-native-profile',driver_free=True,actual_browser_profile_in_portable_data=True)
    finally:
        subprocess.run(['taskkill','/PID',str(process.pid),'/T','/F'],capture_output=True)
        process.wait(timeout=10)

with tempfile.TemporaryDirectory(prefix='convertine-install-') as temp:
    work=Path(temp);folder=work/'app';saved=[];installed=False
    # Silent NSIS creates a shortcut unless /NODESKTOP; preserve any prior user shortcut.
    def known_folder(csidl):
        buf=ctypes.create_unicode_buffer(32768)
        assert ctypes.windll.shell32.SHGetFolderPathW(None,csidl,None,0,buf)==0
        return Path(buf.value)
    for shortcut in [known_folder(0x02)/'Convertine/Convertine.lnk',known_folder(0x10)/'Convertine.lnk']:
        if shortcut.exists():backup=work/f'shortcut-{len(saved)}';shutil.copy2(shortcut,backup);saved.append((shortcut,backup))
    try:
        subprocess.run([str(installer),'/S','/NODESKTOP',f'/D={folder}'],check=True,timeout=90);installed=True
        assert (folder/'convertine.exe').is_file()
        assert (folder/'cli/convertine.exe').is_file()
        assert (folder/'LICENSES/Noto-Sans-OFL.txt').is_file()
        assert (folder/'LICENSES/RUST-NOTICES.txt').is_file()
        subprocess.run([str(folder/'cli/convertine.exe'),'--version'],check=True,capture_output=True)
        assert snapshot(keys[0]) is not None and snapshot(keys[1]) is not None
        record('silent-install-default',explorer_registered=True,bytes=installer.stat().st_size)
        artifacts=out/'installed';artifacts.mkdir(exist_ok=True)
        # First-start engine downloads (hundreds of MB) are outside this smoke.
        desktop_smoke(folder/'convertine.exe',{**{k:v for k,v in os.environ.items() if not k.startswith('CONVERTINE_')},'APPDATA':str(work/'private-roaming'),'LOCALAPPDATA':str(work/'private-local'),'CONVERTINE_NO_AUTO_ENGINES':'1'},False,artifacts)
        uninstall(folder);installed=False
        # Exercise the same explicit opt-out used by the installer checkbox.
        subprocess.run([str(installer),'/S','/NODESKTOP','/NOEXPLORER',f'/D={folder}'],check=True,timeout=90);installed=True
        assert snapshot(keys[0]) is None
        record('installer-opt-out',explorer_absent=True)
        subprocess.run([str(installer),'/S','/NODESKTOP',f'/D={folder}'],check=True,timeout=90)
        assert snapshot(keys[0]) is None, 'Silent reinstall must preserve the stored Explorer opt-out'
        record('silent-reinstall-preserves-opt-out',explorer_absent=True)
        uninstall(folder);installed=False
        portable_folder=work/'portable';portable_folder.mkdir()
        with zipfile.ZipFile(portable) as archive:archive.extractall(portable_folder)
        clean_env={**{k:v for k,v in os.environ.items() if k not in ('CONVERTINE_DATA_DIR','CONVERTINE_SETTINGS_DB','CONVERTINE_ENGINES_DIR','CONVERTINE_SMOKE_DATA')},'CONVERTINE_NO_AUTO_ENGINES':'1'}
        portable_before={k:snapshot(k) for k in keys}
        artifacts=out/'portable';artifacts.mkdir(exist_ok=True)
        desktop_smoke(portable_folder/'convertine.exe',clean_env,True,artifacts)
        assert (portable_folder/'data/settings.sqlite').exists()
        assert (portable_folder/'data/webview2').is_dir()
        native_profile_smoke(portable_folder/'convertine.exe',clean_env,portable_folder/'data')
        text=portable_folder/'sample.txt';text.write_text('Türkçe ğüşöçıİ',encoding='utf-8')
        run=subprocess.run([str(portable_folder/'cli/convertine.exe'),'convert',str(text),'--to','pdf','--output',str(portable_folder/'outputs'),'--json'],env=clean_env,check=True,capture_output=True,text=True,encoding='utf-8')
        output=Path(json.loads(run.stdout)['output']);assert output.is_file()
        assert not (portable_folder/'cli/data').exists()
        assert {k:snapshot(k) for k in keys}==portable_before
        record('portable-cli',verified_pdf=True,shared_data=True,convertine_registry_unchanged=True,zip_bytes=portable.stat().st_size)
    finally:
        if installed and (folder/'uninstall.exe').exists():uninstall(folder)
        for key,value in before.items():restore(key,value)
        for shortcut,backup in saved:shortcut.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(backup,shortcut)
record('PASS',temporary_install_deleted=True,preexisting_preferences_restored=True)
