"""Run an explicit argv with Rust and MSVC path remapping (release builds only)."""
import os
from pathlib import Path
import shlex
import subprocess
import sys

def release_environment(root: Path, original=None):
    env = dict(os.environ if original is None else original)
    profile = Path(env.get('USERPROFILE', str(Path.home())))
    mappings = [(profile, '/build/user'), (Path(env.get('CARGO_HOME', profile/'.cargo')), '/build/cargo'),
                (Path(env.get('RUSTUP_HOME', profile/'.rustup')), '/build/rustup'),
                (root, '/build/convertine'), (root/'.deps', '/build/convertine/deps')]
    flags = env.get('CARGO_ENCODED_RUSTFLAGS', '').split('\x1f') if env.get('CARGO_ENCODED_RUSTFLAGS') else shlex.split(env.get('RUSTFLAGS', ''))
    for source, target in mappings:
        for spelling in sorted({str(source), source.as_posix()}): flags.append(f'--remap-path-prefix={spelling}={target}')
    env.pop('RUSTFLAGS', None)
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    # MSVC uses the first matching mapping; rustc uses the last matching mapping.
    native = '/experimental:deterministic ' + ' '.join(f'"/pathmap:{source}={target}"' for source,target in reversed(mappings))
    env['CONVERTINE_NATIVE_PATHMAP'] = native
    # cc-rs otherwise passes quoted Windows *FLAGS literally to cl.exe.
    env['CC_SHELL_ESCAPED_FLAGS'] = '1'
    for key in ['CFLAGS','CXXFLAGS']:
        env[key] = (env.get(key,'') + ' ' + native).strip()
    return env

if __name__ == '__main__':
    if len(sys.argv) < 2: raise SystemExit('Expected a build command argv')
    root = Path(__file__).resolve().parent.parent
    raise SystemExit(subprocess.run(sys.argv[1:],cwd=root,env=release_environment(root)).returncode)
