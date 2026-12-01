"""Assemble the signed Windows release assets and Tauri update feed."""
import hashlib
import json
from pathlib import Path
import shutil

from release_support import project_version


ROOT = Path(__file__).resolve().parents[1]
DOWNLOADS = "https://github.com/googIeuser/convertine/releases/download"


def main():
    version = project_version(ROOT)
    name = f"Convertine_{version}_x64-setup.exe"
    installer = ROOT / "target/x86_64-pc-windows-msvc/release/bundle/nsis" / name
    signature = installer.with_suffix(".exe.sig")
    portable = ROOT / f"target/portable/Convertine_{version}_windows-x64-portable.zip"
    assets = ROOT / "target/release-assets"
    assets.mkdir()
    for source in (installer, signature, portable):
        shutil.copy2(source, assets / source.name)
    manifest = {
        "version": version,
        "platforms": {
            "windows-x86_64": {
                "signature": signature.read_text(encoding="utf-8").strip(),
                "url": f"{DOWNLOADS}/v{version}/{name}",
            }
        },
    }
    (assets / "latest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    with (assets / "SHA256SUMS.txt").open("w", encoding="ascii") as output:
        for path in sorted(assets.iterdir()):
            if path.name != "SHA256SUMS.txt":
                with path.open("rb") as artifact:
                    digest = hashlib.file_digest(artifact, "sha256").hexdigest()
                output.write(f"{digest}  {path.name}\n")


if __name__ == "__main__":
    main()
