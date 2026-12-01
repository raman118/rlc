#!/usr/bin/env python3
import hashlib
import json
from pathlib import Path
import urllib.request
root = Path(__file__).resolve().parents[2]
out = root / 'target/distribution/tools'
out.mkdir(parents=True, exist_ok=True)
for name, entry in json.loads((root / 'packaging/native/appimage-tools.json').read_text()).items():
    path = out / name
    if not path.exists():
        urllib.request.urlretrieve(entry['url'], path)
    if hashlib.sha256(path.read_bytes()).hexdigest() != entry['sha256']:
        raise SystemExit(f'{name}: checksum mismatch (upstream continuous assets may have changed; review lock update)')
    path.chmod(0o755)
    print(path)
