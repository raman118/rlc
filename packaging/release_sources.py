#!/usr/bin/env python3
"""Collect exact RLC/direct native sources alongside binary release artifacts."""
import json
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from distribute import ROOT, WORK, copy, version, fresh, archive_tree

out = WORK / 'artifacts'
out.mkdir(parents=True, exist_ok=True)
subprocess.run(['git', 'archive', '--format=tar.gz', f'--prefix=rlc-{version()}/',
                '-o', str(out / f'rlc-{version()}-source.tar.gz'), 'HEAD'], cwd=ROOT, check=True)
for item in json.loads((ROOT / 'packaging/native/sources.json').read_text()).values():
    name = item['url'].rsplit('/', 1)[1]
    copy(WORK / 'downloads' / name, out / name)

# Include exact locked Rust source, including platform-specific transitive crates.
vendor = fresh(WORK / 'crate-sources')
with (WORK / 'vendor-config.toml').open('w') as config:
    subprocess.run(['cargo', 'vendor', '--locked', '--versioned-dirs', str(vendor)], cwd=ROOT, stdout=config, check=True)
archive_tree(vendor, out / f'rlc-{version()}-crate-sources.tar.gz')
