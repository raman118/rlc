#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release -p rlc "$@"
python3 tools/license_inventory.py
rlc_stage="$PWD/target/package"
rm -rf "$rlc_stage"
install -Dm755 target/release/rlc "$rlc_stage/usr/bin/rlc"
install -Dm644 LICENSE "$rlc_stage/usr/share/licenses/rlc/LICENSE"
mkdir -p "$rlc_stage/usr/share/doc/rlc/docs"
cp -a docs/. "$rlc_stage/usr/share/doc/rlc/docs/"
install -Dm644 config.example.toml "$rlc_stage/usr/share/doc/rlc/config.example.toml"
install -Dm644 README.md "$rlc_stage/usr/share/doc/rlc/README.md"
install -Dm644 packaging/rlc.desktop "$rlc_stage/usr/share/applications/rlc.desktop"
cp -a target/licenses "$rlc_stage/usr/share/doc/rlc/third-party"
rlc_epoch="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}"
tar --sort=name --mtime="@$rlc_epoch" --owner=0 --group=0 --numeric-owner \
  -cf - -C "$rlc_stage" usr | gzip -n > target/rlc-linux.tar.gz
printf 'Staged under %s\nArchive: target/rlc-linux.tar.gz\n' "$rlc_stage"
