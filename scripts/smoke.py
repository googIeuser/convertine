"""Exercise the built CLI against a generated fixture; keep artifacts in .deps."""
from pathlib import Path
import json
import struct
import subprocess
import zlib

root = Path(__file__).resolve().parent.parent
work = root / '.deps/smoke'
work.mkdir(parents=True, exist_ok=True)
png = work / 'çalışma ğüş 文件.png'
def chunk(kind, data):
    return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
rows = b''.join(b'\0' + bytes(v for x in range(64) for v in (x*4, y*5, (x+y)%256, 255)) for y in range(48))
png.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 64, 48, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b''))
exe = root / 'target/debug/convertine.exe'
def call(*args):
    result = subprocess.run([str(exe), *map(str, args), '--json'], capture_output=True, encoding='utf-8', check=True)
    data = json.loads(result.stdout)
    print(json.dumps({'command': list(map(str,args)), 'result': data}, ensure_ascii=False))
    return data
jpeg = call('convert', png, '--to', 'jpg', '--output', work / 'jpeg')
call('verify-jxl', jpeg['output'])
jxl = call('convert', png, '--to', 'jxl', '--lossless', '--output', work / 'jxl')
call('convert', jxl['output'], '--to', 'png', '--lossless', '--output', work / 'back')
call('pdf', jpeg['output'], png, '--output', work / 'pdf')
