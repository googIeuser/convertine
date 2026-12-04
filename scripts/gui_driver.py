"""Isolated, owned-process-only Tauri WebDriver harness for GUI regression scripts."""
import base64
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parent.parent


def wait(fn, label, seconds=30):
    end = time.monotonic() + seconds
    last = None
    while time.monotonic() < end:
        try:
            result = fn()
            if result:
                return result
        except Exception as error:
            last = str(error)
        time.sleep(.12)
    raise AssertionError(f'{label}: timeout; {last}')


def port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


class Driver:
    def __init__(self, reports):
        self.reports = Path(reports)
        self.reports.mkdir(parents=True, exist_ok=True)
        self.work = self.reports / f'data-{time.time_ns()}'
        self.work.mkdir()
        self.out = self.work / 'output'
        self.out.mkdir()
        self.session = None

    def __enter__(self):
        # Never close or attach to an owner's running installation.
        check = subprocess.run(['powershell', '-NoProfile', '-Command',
            'Get-CimInstance Win32_Process -Filter "Name=\'convertine.exe\'" | Select-Object -ExpandProperty ProcessId'],
            capture_output=True, text=True)
        if check.stdout.strip():
            raise RuntimeError('Convertine is already running; leave it open and report this blocker.')
        hp, np = port(), port()
        self.base = f'http://127.0.0.1:{hp}'
        env = {**os.environ, 'CONVERTINE_SMOKE_DATA': str(self.work),
               'CONVERTINE_DATA_DIR': str(self.work), 'CONVERTINE_ENGINES_DIR': str(self.work / 'engines'),
               # Audits assert on missing engines; keep first-start downloads out of them.
               'CONVERTINE_NO_AUTO_ENGINES': '1'}
        self.log = (self.work / 'driver.log').open('w', encoding='utf-8')
        self.process = subprocess.Popen([shutil.which('tauri-driver') or str(Path.home()/'.cargo/bin/tauri-driver.exe'),
            '--port', str(hp), '--native-port', str(np), '--native-driver', str(ROOT/'.deps/webdriver/msedgedriver.exe')],
            env=env, stdout=self.log, stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            wait(lambda: self.request('GET', '/status'), 'driver ready')
            self.session = self.request('POST', '/session', {'capabilities': {'alwaysMatch': {'tauri:options': {
                'application': str(ROOT/'target/x86_64-pc-windows-msvc/debug/convertine.exe')}}}})['sessionId']
            self.wd('POST', '/timeouts', {'script': 120000, 'implicit': 0})
            wait(lambda: self.ex('return !!window.__CONVERTINE_SMOKE__'), 'app mounted')
            return self
        except BaseException:
            self.__exit__(None, None, None)
            raise

    def __exit__(self, *_):
        if self.session:
            try:
                self.request('DELETE', f'/session/{self.session}')
            except Exception:
                pass
        subprocess.run(['taskkill', '/PID', str(self.process.pid), '/T', '/F'], capture_output=True)
        self.log.close()

    def request(self, method, path, data=None):
        payload = None if data is None else json.dumps(data).encode()
        try:
            with urllib.request.urlopen(urllib.request.Request(self.base+path, data=payload, method=method,
                    headers={'Content-Type': 'application/json'}), timeout=150) as response:
                value = json.load(response).get('value')
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode()) from error
        if isinstance(value, dict) and 'error' in value:
            raise RuntimeError(value)
        return value

    def wd(self, method, path, data=None):
        return self.request(method, f'/session/{self.session}'+path, data)

    def ex(self, script, *args):
        return self.wd('POST', '/execute/sync', {'script': script, 'args': list(args)})

    def async_(self, script, *args):
        return self.wd('POST', '/execute/async', {'script': script, 'args': list(args)})

    def ipc(self, command, args=None):
        result = self.async_('const cb=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke(arguments[0],arguments[1]).then(v=>cb({ok:v}),e=>cb({error:String(e)}));', command, args or {})
        assert 'ok' in result, (command, result)
        return result['ok']

    def click(self, selector):
        ref = wait(lambda: self.ex('return document.querySelector(arguments[0])', selector), selector)
        self.wd('POST', f'/element/{ref["element-6066-11e4-a52e-4f735466cecf"]}/click', {})

    def text(self, label, selector='button'):
        ref = wait(lambda: self.ex('return [...document.querySelectorAll(arguments[0])].find(e=>e.textContent.trim()===arguments[1])', selector, label), label)
        self.wd('POST', f'/element/{ref["element-6066-11e4-a52e-4f735466cecf"]}/click', {})

    def fill(self, selector, value):
        self.ex('const e=document.querySelector(arguments[0]);Object.getOwnPropertyDescriptor(e instanceof HTMLTextAreaElement?HTMLTextAreaElement.prototype:HTMLInputElement.prototype,"value").set.call(e,arguments[1]);e.dispatchEvent(new Event("input",{bubbles:true}));', selector, value)

    def nav(self, index):
        self.click(f'.nav-item:nth-child({index+1})')
        time.sleep(.22)

    def add(self, paths):
        result = self.async_('const cb=arguments[arguments.length-1];window.__CONVERTINE_SMOKE__.addFiles(arguments[0]).then(()=>cb(true),e=>cb(String(e)));', [str(p) for p in paths])
        assert result is True, result
        self.ex('window.__CONVERTINE_SMOKE__.setOutput(arguments[0])', str(self.out))

    def shot(self, name):
        path = self.reports / f'{name}.png'
        path.write_bytes(base64.b64decode(self.wd('GET', '/screenshot')))
        return path

    def choose(self, value, label='Target format'):
        self.click(f'[role=combobox][aria-label="{label}"]')
        self.text(value.upper(), '[role=option]')

    def enqueue(self, paths, target, options=None, output=None, conflict='rename'):
        return self.ipc('enqueue', {'requests': [{'inputs': [str(p) for p in paths], 'to': target,
            'options': options or {}, 'output_dir': str(output or self.out), 'conflict': conflict}]})[0]

    def job(self, job_id):
        return next((r for r in self.ipc('queue_page', {'view': 'all', 'offset': 0, 'limit': 100})['rows'] if r['id'] == job_id), None)

    def finish(self, job_id, state='done'):
        job = wait(lambda: (j if (j := self.job(job_id))['state'] in ['done','failed','cancelled'] else None), f'job {job_id}', 120)
        assert job['state'] == state, job
        return job
