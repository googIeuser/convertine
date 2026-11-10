"""Reproducible release CLI stage timings; FFmpeg is used only to generate fixtures."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

root = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser()
parser.add_argument('--label', default='after')
parser.add_argument('--sizes', nargs='+', type=int, default=[12, 48])
parser.add_argument('--max-jxl-seconds', type=float, default=3.0)
args = parser.parse_args()
work = root / '.deps/perf'
work.mkdir(parents=True, exist_ok=True)
results = []
for mp in args.sizes:
    width, height = {12: (4000, 3000), 48: (8000, 6000)}[mp]
    source = work / f'{mp}mp.jpg'
    if not source.exists():
        subprocess.run(['ffmpeg', '-hide_banner', '-loglevel', 'error', '-f', 'lavfi', '-i', f'testsrc2=size={width}x{height}:rate=1', '-frames:v', '1', '-q:v', '2', '-y', str(source)], check=True)
    for target in ['jxl', 'png', 'webp', 'pdf']:
        command = [str(root / 'target/release/convertine.exe'), 'convert', str(source), '--to', target, '--output', str(work / args.label / f'{mp}-{target}'), '--json']
        start = time.perf_counter()
        run = subprocess.run(command, capture_output=True, encoding='utf-8', env={**os.environ, 'CONVERTINE_PROFILE': '1', 'CONVERTER_PROFILE': '1'})
        record = {'mp': mp, 'target': target, 'seconds': time.perf_counter()-start, 'exit': run.returncode, 'input_bytes': source.stat().st_size,
                  'stages': [json.loads(line[8:]) for line in run.stderr.splitlines() if line.startswith('PROFILE ')]}
        if run.returncode:
            record['stderr'] = run.stderr
        else:
            record['result'] = json.loads(run.stdout)
        results.append(record)
        print(json.dumps(record, ensure_ascii=False), flush=True)
(work / f'{args.label}.json').write_text(json.dumps(results, indent=2, ensure_ascii=False), encoding='utf-8')
assert all(r['exit'] == 0 for r in results), 'Conversion failed; see measured results'
assert all(r['seconds'] <= args.max_jxl_seconds for r in results if r['target'] == 'jxl' and r['mp'] == 12), '12 MP JPEG reconstruction performance regression'
