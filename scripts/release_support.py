"""Public release metadata; never include local checkout paths."""
import json
from pathlib import Path
import tomllib

def clean_cargo_package(value: str) -> str:
    return value.split(' (', 1)[0].strip()

def project_version(root: Path) -> str:
    cargo = tomllib.loads((root/'Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
    desktop = json.loads((root/'src-tauri/tauri.conf.json').read_text(encoding='utf-8'))['version']
    if cargo != desktop or not isinstance(cargo, str):
        raise ValueError('Cargo and desktop versions must match')
    return cargo
