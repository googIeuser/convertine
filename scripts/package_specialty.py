"""Build the Windows x64 photo/CAD runtime shipped with Convertine."""
import hashlib
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
PYTHON_VERSION = "3.13.17"
PYTHON_SHA256 = "9e35319bffedab8b36ad44d8f377cb4f1733bcec257a0b6d04d94f01486ddb38"


def main():
    if sys.platform != "win32" or sys.version_info[:2] != (3, 13):
        raise SystemExit("Run the specialty packaging step with Windows x64 Python 3.13")
    deps = ROOT / ".deps"
    deps.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="specialty-", dir=deps) as temporary:
        work = Path(temporary)
        runtime = work / "runtime"
        url = f"https://www.python.org/ftp/python/{PYTHON_VERSION}/python-{PYTHON_VERSION}-embed-amd64.zip"
        with urllib.request.urlopen(url, timeout=30) as response:
            data = response.read(32 * 1024 * 1024 + 1)
        if hashlib.sha256(data).hexdigest() != PYTHON_SHA256:
            raise SystemExit("Embedded Python SHA-256 mismatch")
        archive = work / "python.zip"
        archive.write_bytes(data)
        with zipfile.ZipFile(archive) as source:
            source.extractall(runtime)
        subprocess.run([
            sys.executable, "-m", "pip", "--disable-pip-version-check", "install",
            "--require-hashes", "--only-binary=:all:", "--no-compile",
            "--target", str(runtime / "packages"),
            "-r", str(ROOT / "scripts/specialty-requirements.txt"),
        ], check=True)
        launchers = runtime / "packages" / "bin"
        if launchers.exists():
            shutil.rmtree(launchers)
        (runtime / "python313._pth").write_text("python313.zip\n.\npackages\n", encoding="ascii")
        shutil.copy2(ROOT / "scripts/specialty_worker.py", runtime)
        shutil.copy2(ROOT / "scripts/specialty-requirements.txt", runtime)
        subprocess.run([
            str(runtime / "python.exe"), "-I", "-B", "-c",
            "import ezdxf, matplotlib, rawpy; from PIL import features; "
            "assert features.check('avif') and features.check('webp')",
        ], check=True, cwd=runtime)
        destination = deps / "specialty"
        if destination.exists():
            shutil.rmtree(destination)
        shutil.copytree(runtime, destination)


if __name__ == "__main__":
    main()
