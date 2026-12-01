#!/usr/bin/env python3
"""Fetch a checksum-pinned actionlint binary into target/infrastructure/tools."""
import hashlib
import json
from pathlib import Path
import platform
import tarfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    system = {'Linux': 'linux', 'Darwin': 'darwin', 'Windows': 'windows'}.get(platform.system())
    machine = {'x86_64': 'amd64', 'amd64': 'amd64', 'arm64': 'arm64', 'aarch64': 'arm64'}.get(platform.machine().lower())
    key = f'{system}_{machine}'
    lock = json.loads((ROOT / '.github/actionlint.json').read_text())
    if key not in lock['artifacts']:
        raise SystemExit(f'No reviewed actionlint archive for {key}; use a supported builder.')
    item = lock['artifacts'][key]
    output = ROOT / 'target/infrastructure/tools'
    output.mkdir(parents=True, exist_ok=True)
    archive = output / item['url'].rsplit('/', 1)[1]
    if not archive.exists():
        temporary = archive.with_suffix(archive.suffix + '.part')
        with urllib.request.urlopen(item['url'], timeout=60) as response, temporary.open('wb') as stream:
            import shutil
            shutil.copyfileobj(response, stream)
        temporary.replace(archive)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != item['sha256']:
        raise SystemExit('actionlint archive checksum mismatch; refusing extraction')
    name = 'actionlint.exe' if system == 'windows' else 'actionlint'
    # Extract only the known root binary, not arbitrary paths from an archive.
    if archive.suffix == '.zip':
        with zipfile.ZipFile(archive) as bundle:
            data = bundle.read(name)
    else:
        with tarfile.open(archive) as bundle:
            data = bundle.extractfile(name).read()
    binary = output / name
    binary.write_bytes(data)
    binary.chmod(0o755)
    print(binary)


if __name__ == '__main__':
    main()
