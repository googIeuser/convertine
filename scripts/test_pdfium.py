"""Install pinned PDFium only into a disposable directory and run real API tests."""
import json
import os
import pathlib
import subprocess
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
with tempfile.TemporaryDirectory(prefix="convertine-pdfium-test-") as directory:
    env = dict(os.environ, CONVERTINE_ENGINES_DIR=directory, CONVERTINE_TEST_EXTERNAL_ENGINES="1")
    cli = root / "target/release/convertine.exe"
    result = subprocess.run([str(cli), "--json", "engines", "install", "pdfium", "--accept-license"], cwd=root, env=env, check=True, capture_output=True, text=True, encoding="utf-8")
    print(result.stdout, flush=True)
    subprocess.run(["cargo", "test", "-p", "convertine-core", "--test", "pdf_tools", "pdfium_render_and_text_if_installed", "--", "--nocapture"], cwd=root, env=env, check=True)
print(json.dumps({"temporary_directory_removed": not pathlib.Path(directory).exists()}))
