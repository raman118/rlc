#!/bin/sh
# Source checkout entry point; release artifacts include a standalone rlc-install.sh.
set -eu
rlc_source_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec python3 "$rlc_source_dir/packaging/linux/installer.py" "$@"
