#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
python3 packaging/native/fetch.py
rlc_root="$PWD"
rlc_prefix="$rlc_root/target/distribution/native"
rlc_jobs="${RLC_BUILD_JOBS:-2}"
export TMPDIR="$rlc_root/target/distribution/tmp"
mkdir -p "$TMPDIR"
mkdir -p "$rlc_prefix" "$rlc_root/target/distribution/native-build/ffmpeg" "$rlc_root/target/distribution/native-build/libass"
rlc_extra=()
rlc_ass_extra=()
case "$(uname -s)" in
  MINGW*|MSYS*) rlc_extra+=(--target-os=mingw32 --arch=x86_64 --enable-w32threads --disable-pthreads); rlc_ass_extra+=(--disable-fontconfig) ;;
  Darwin) rlc_ass_extra+=(--disable-fontconfig) ;;
esac
cd "$rlc_root/target/distribution/native-build/ffmpeg"
"$rlc_root/target/distribution/sources/ffmpeg-9.0.2/configure" \
  --prefix="$rlc_prefix" --cc="${CC:-cc}" --cxx="${CXX:-c++}" --disable-static --enable-shared --enable-pic \
  --disable-gpl --disable-nonfree --disable-version3 --disable-autodetect \
  --disable-doc --disable-programs --disable-network --disable-avdevice --disable-avfilter \
  --enable-avcodec --enable-avformat --enable-swresample --enable-swscale ${rlc_extra[@]+"${rlc_extra[@]}"}
make -j"$rlc_jobs"
make install
cp ffbuild/config.log "$rlc_prefix/ffmpeg-config.log"
cd "$rlc_root/target/distribution/native-build/libass"
"$rlc_root/target/distribution/sources/libass-0.17.5/configure" \
  --prefix="$rlc_prefix" --disable-static --enable-shared ${rlc_ass_extra[@]+"${rlc_ass_extra[@]}"}
make -j"$rlc_jobs"
make install
cp config.log "$rlc_prefix/libass-config.log"
cp "$rlc_root/packaging/native/sources.json" "$rlc_prefix/sources.json"
printf 'Native prefix: %s\nSet PKG_CONFIG_PATH, LIBRARY_PATH and loader paths to this prefix before building Rust.\n' "$rlc_prefix"
