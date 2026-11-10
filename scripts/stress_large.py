"""Real 5+ GiB conversion run. The entire generated dataset is deleted on exit.

Uses development-only psutil from .deps/python for sampled process-tree RSS.
"""
from pathlib import Path
import json, os, shutil, struct, subprocess, sys, tarfile, tempfile, time, zlib
root=Path(__file__).resolve().parent.parent
sys.path.insert(0,str(root/'.deps/python'))
import psutil
out=root/'.deps/reports/phase4/current';out.mkdir(parents=True,exist_ok=True)
cli=root/'target/release/convertine.exe'
runner=root/'target/release/examples/stress_queue.exe'
results=[]
def run(command,env):
    start=time.perf_counter();peak=0
    with tempfile.TemporaryFile() as output:
        process=subprocess.Popen([str(x) for x in command],stdout=output,stderr=subprocess.STDOUT,env=env)
        ps=psutil.Process(process.pid)
        while process.poll() is None:
            try:
                rss=sum(p.memory_info().rss for p in [ps,*ps.children(recursive=True)] if p.is_running())
                peak=max(peak,rss)
            except (psutil.NoSuchProcess,psutil.AccessDenied):pass
            time.sleep(.05)
        output.seek(0);text=output.read().decode('utf-8',errors='replace')
    row={'command':[str(x) if Path(str(x)).name not in ('convertine.exe','stress_queue.exe') else Path(str(x)).name for x in command], 'seconds':time.perf_counter()-start,'sampled_tree_peak_rss':peak,'exit':process.returncode}
    if process.returncode:row['error']=text[-8000:]
    elif command[0]==runner:row['queue']=json.loads(text)
    results.append(row);print(json.dumps(row),flush=True)
    (out/'large-stress-data.json').write_text(json.dumps(results,indent=2),encoding='utf-8')
    assert process.returncode==0,text[-8000:]
    return row

def png(path,index):
    def chunk(t,b):return struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
    pixels=b''.join(b'\0'+bytes((x*13+y*7+index)%256 for x in range(64*3)) for y in range(48))
    path.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',64,48,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b''))

with tempfile.TemporaryDirectory(prefix='convertine-large-',dir=root/'.deps') as temp:
    work=Path(temp);inputs=work/'input';inputs.mkdir()
    groups=[('images','webp',1200),('documents','pdf',400),('data','json',400),('audio','flac',8),('archives','tgz',1),('video','mp4',1)]
    for name,_,_ in groups:(inputs/name).mkdir()
    for i in range(1200):png(inputs/'images'/f'çalışma 文件-{i:04}.png',i)
    for i in range(400):(inputs/'documents'/f'belge-{i:04}.txt').write_text('Türkçe ğüşöçıİ — Unicode file conversion.\n'*10,encoding='utf-8')
    for i in range(400):(inputs/'data'/f'veri-{i:04}.csv').write_text('name,value\nçalışma,001\n文件,002\n',encoding='utf-8')
    # Allocated bytes, not sparse/truncated files. WAV silence is intentionally compressible.
    zero=bytes(4*1024*1024);payload=576*1024*1024
    for i in range(8):
        with (inputs/'audio'/f'ses-{i}.wav').open('wb') as f:
            f.write(b'RIFF'+struct.pack('<I',payload+36)+b'WAVEfmt '+struct.pack('<IHHIIHH',16,1,2,48000,192000,4,16)+b'data'+struct.pack('<I',payload))
            for _ in range(payload//len(zero)):f.write(zero)
        print(f'generated WAV {i+1}/8',flush=True)
    blob=work/'payload.bin'
    with blob.open('wb') as f:
        for _ in range(192):f.write(zero)
    with tarfile.open(inputs/'archives'/'sıfırlar.tar','w',format=tarfile.USTAR_FORMAT) as tar:tar.add(blob,arcname='çalışma.bin')
    blob.unlink()
    subprocess.run(['ffmpeg','-v','error','-f','lavfi','-i','testsrc2=size=1280x720:rate=24','-f','lavfi','-i','sine=duration=10','-t','10','-c:v','libx264','-preset','ultrafast','-threads','2','-c:a','aac',str(inputs/'video'/'film.mov')],check=True)
    total=sum(p.stat().st_size for p in inputs.rglob('*') if p.is_file());count=sum(1 for p in inputs.rglob('*') if p.is_file())
    assert total>=5*1024**3,total
    record={'dataset_bytes':total,'dataset_gib':total/1024**3,'files':count,'categories':dict((n,c) for n,_,c in groups),'content':'1200 PNG, 400 Turkish TXT, 400 CSV, 8 allocated silent PCM WAV, TAR with 768 MiB zeros, real MOV h264/aac','rss_method':'sum of process-tree RSS sampled every 50 ms','deleted_after_run':False}
    results.append(record);print(json.dumps(record),flush=True)
    env={**os.environ,'CONVERTINE_DATA_DIR':str(work/'state'),'CONVERTINE_SETTINGS_DB':str(work/'state/settings.sqlite'),'CONVERTINE_ENGINES_DIR':str(work/'state/engines')}
    start=time.perf_counter()
    for name,target,_ in groups:run([cli,'batch',inputs/name,'--to',target,'--output',work/'cli-output'/name,'--jobs','2'],env)
    record['cli_seconds']=time.perf_counter()-start;record['cli_mib_s']=total/1024**2/record['cli_seconds']
    requests=[]
    for name,target,_ in groups:
        for file in (inputs/name).iterdir():requests.append({'inputs':[str(file)],'to':target,'output_dir':str(work/'queue-output'/name),'options':{},'conflict':'rename'})
    manifest=work/'manifest.json';manifest.write_text(json.dumps(requests),encoding='utf-8')
    queue=run([runner,manifest,work/'queue.sqlite'],env)
    record['queue_seconds']=queue['seconds'];record['queue_mib_s']=total/1024**2/queue['seconds']
    assert sum(1 for p in (work/'cli-output').rglob('*') if p.is_file())==count
    assert sum(1 for p in (work/'queue-output').rglob('*') if p.is_file())==count
    assert not list(work.rglob('*.partial'))
record['deleted_after_run']=not work.exists()
(out/'large-stress-data.json').write_text(json.dumps(results,indent=2),encoding='utf-8')
print(json.dumps({'PASS':True,'deleted':not work.exists(),'bytes':total,'files':count,'cli_seconds':record['cli_seconds'],'queue_seconds':record['queue_seconds']}),flush=True)
