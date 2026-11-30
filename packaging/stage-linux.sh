#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p rlc "$@"
rlc_stage="$PWD/target/package"
install -Dm755 target/release/rlc "$rlc_stage/usr/bin/rlc"
install -Dm644 LICENSE "$rlc_stage/usr/share/licenses/rlc/LICENSE"
mkdir -p "$rlc_stage/usr/share/doc/rlc/docs"
cp -a docs/. "$rlc_stage/usr/share/doc/rlc/docs/"
install -Dm644 config.example.toml "$rlc_stage/usr/share/doc/rlc/config.example.toml"
install -Dm644 README.md "$rlc_stage/usr/share/doc/rlc/README.md"
install -Dm644 packaging/rlc.desktop "$rlc_stage/usr/share/applications/rlc.desktop"
tar -czf target/rlc-linux.tar.gz -C "$rlc_stage" usr
printf 'Staged under %s\nArchive: target/rlc-linux.tar.gz\n' "$rlc_stage"
