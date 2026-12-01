#!/usr/bin/env python3
"""Fetch only checksum-pinned native sources; never install system files."""
import hashlib
import json
from pathlib import Path
import tarfile
import shutil
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
SOURCES = json.loads((ROOT / 'packaging/native/sources.json').read_text())

def fetch():
    base = ROOT / 'target/distribution'
    downloads = base / 'downloads'
    sources = base / 'sources'
    downloads.mkdir(parents=True, exist_ok=True)
    sources.mkdir(parents=True, exist_ok=True)
    for name, item in SOURCES.items():
        archive = downloads / item['url'].rsplit('/', 1)[1]
        if not archive.exists():
            temporary = archive.with_suffix(archive.suffix + '.part')
            # GitHub release redirects can be cached after their JWT expires.
            # Retry once with an uncached URL; the locked digest is still mandatory.
            try:
                request = urllib.request.Request(item['url'], headers={'Cache-Control': 'no-cache'})
                with urllib.request.urlopen(request, timeout=60) as source, temporary.open('wb') as target:
                    shutil.copyfileobj(source, target)
            except urllib.error.HTTPError as error:
                if error.code not in {403, 502, 503, 618}:
                    raise
                separator = '&' if '?' in item['url'] else '?'
                url = item['url'] + separator + 'rlc_fetch=' + str(time.time_ns())
                with urllib.request.urlopen(url, timeout=60) as source, temporary.open('wb') as target:
                    shutil.copyfileobj(source, target)
            temporary.replace(archive)
        actual = hashlib.sha256(archive.read_bytes()).hexdigest()
        if actual != item['sha256']:
            raise SystemExit(f'{name}: checksum mismatch; refusing to use {archive}')
        destination = sources / item['directory']
        if not destination.exists():
            with tarfile.open(archive) as bundle:
                bundle.extractall(sources, filter='data')
        print(f'{name}: {actual}', flush=True)

if __name__ == '__main__':
    fetch()
