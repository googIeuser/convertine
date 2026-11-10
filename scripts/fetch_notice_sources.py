"""Explicit development step: recover omitted notices from official source repos.

Uses each registry package's .cargo_vcs_info commit, not an unpinned branch.
No application or build/startup command invokes this network step automatically.
"""
from pathlib import Path
import base64, concurrent.futures, json, subprocess, tomllib
root=Path(__file__).resolve().parent.parent
cache=Path.home()/'.cargo/registry/src'
output=root/'LICENSES/upstream';output.mkdir(exist_ok=True)
names=['alloc-stdlib-0.3.0','difflib-0.4.0','libwebp-sys-0.14.4','selectors-0.38.0','tauri-plugin-2.7.2','webview2-com-0.39.1','webview2-com-macros-0.8.1','webview2-com-sys-0.39.1']
def api(path):
    result=subprocess.run(['gh','api',path],check=True,capture_output=True,text=True,encoding='utf-8')
    return json.loads(result.stdout)
def fetch(name):
    source=next(cache.glob('*/'+name));meta=tomllib.loads((source/'Cargo.toml').read_text(encoding='utf-8'))['package']
    repo=meta['repository'].removeprefix('https://github.com/').removesuffix('.git')
    vcs=json.loads((source/'.cargo_vcs_info.json').read_text()) if (source/'.cargo_vcs_info.json').exists() else {}
    ref=vcs.get('git',{}).get('sha1')
    if not ref:
        # Old dev-only difflib has no vcs metadata: resolve the actual source commit
        # first and record it, without pretending it is the package's original commit.
        ref=api(f'repos/{repo}/commits/HEAD')['sha'];origin='upstream current license (old dev-only crate lacks vcs metadata)'
    else:origin='published package source commit'
    files=api(f'repos/{repo}/contents/?ref={ref}')
    files=[f for f in files if f['type']=='file' and f['name'].lower().startswith(('license','licence','copying','notice','copyright'))]
    texts=[f'Package: {name}',f'Source: https://github.com/{repo}/tree/{ref}',f'Provenance: {origin}','']
    for file in files:
        item=api(f'repos/{repo}/contents/{file["path"]}?ref={ref}')
        texts.extend(['--- '+file['path']+' ---',base64.b64decode(item['content']).decode('utf-8',errors='replace'),''])
    if not files:return {'package':name,'missing':True,'repository':repo,'ref':ref}
    (output/(name+'.txt')).write_text('\n'.join(texts),encoding='utf-8')
    return {'package':name,'notice_files':len(files),'ref':ref}
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
    for result in pool.map(fetch,names):print(json.dumps(result),flush=True)
