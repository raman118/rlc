#!/usr/bin/env bash
# Pinned native security baseline for CI; never installs system files.
set -euo pipefail
cd "$(dirname "$0")/.."
rlc_ass_root="$PWD/target/native-libass"
rlc_ass_commit=4a05d8127f525943ebf45fdc6497c9e665947f0d
mkdir -p "$rlc_ass_root"
if [[ ! -d "$rlc_ass_root/src/.git" ]]; then
  git init "$rlc_ass_root/src"
fi
git -C "$rlc_ass_root/src" fetch --depth 1 https://github.com/libass/libass.git "$rlc_ass_commit"
git -C "$rlc_ass_root/src" checkout --detach "$rlc_ass_commit"
[[ "$(git -C "$rlc_ass_root/src" rev-parse HEAD)" == "$rlc_ass_commit" ]]
cd "$rlc_ass_root/src"
./autogen.sh
./configure --prefix="$rlc_ass_root/install" --disable-static
make -j2
make install
