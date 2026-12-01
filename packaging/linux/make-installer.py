#!/usr/bin/env python3
from pathlib import Path
root = Path(__file__).resolve().parents[2]
output = root / 'target/distribution/artifacts/rlc-install.sh'
output.parent.mkdir(parents=True, exist_ok=True)
source = (root / 'packaging/linux/installer.py').read_text()
# The release script is self-contained; do not curl-pipe unreviewed scripts.
output.write_text('#!/bin/sh\nset -eu\nexec python3 - "$@" <<\'RLC_INSTALLER_PY\'\n_RLC_INSTALLER_SOURCE = ' + repr(source) + '\n' + source + '\nRLC_INSTALLER_PY\n')
output.chmod(0o755)
import sys
sys.path.insert(0, str(root / 'packaging'))
from distribute import version
output.with_name(f'rlc-{version()}-install.sh').write_bytes(output.read_bytes())
output.with_name(f'rlc-{version()}-install.sh').chmod(0o755)
print(output)
