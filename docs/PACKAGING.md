# Development builds and legacy staging

For standalone packages, installers, CI and signing, see
[DISTRIBUTION.md](DISTRIBUTION.md). The staging script described below is a
development convenience; it does not produce the new bundled release packages.

The project is LGPL-2.1-or-later. VLC is an architectural reference, not bundled
source. The legacy staging archive contains rlc and its license/docs/desktop
file; its native libraries remain dynamically linked and platform-supplied.
The new distribution builder bundles reviewed native libraries separately.
Do not redistribute the development machine's FFmpeg build without checking its
actual enabled components and their corresponding redistribution obligations.

## Linux

Install stable Rust, pkg-config, libclang with resource headers, FFmpeg development
libraries (avcodec, avformat, avutil, swresample, swscale), ALSA development files,
libass >= 0.17.5, and a font provider/fonts. Debian-family build dependencies:

```sh
apt install pkg-config libclang-dev ffmpeg libavcodec-dev libavformat-dev \
  libavutil-dev libswresample-dev libswscale-dev libasound2-dev libass-dev \
  fonts-dejavu-core
```

Arch-family equivalents: rust, clang, pkgconf, ffmpeg, alsa-lib, libass, fonts.
Build and stage an archive without installing anything on the system:

```sh
packaging/stage-linux.sh
# Optional VAAPI build:
packaging/stage-linux.sh --features vaapi
```

Outputs are under target/package/ and target/rlc-linux.tar.gz. This staging tree
can become a distro package's payload; it is not a standalone portable binary
bundle. Check `ldd target/package/usr/bin/rlc` on the target distro. The desktop
entry opens local files using `rlc play %f`. No desktop installation is performed
by the staging script. Tested locally on Linux only.

VAAPI is opt-in at build time and Linux only. It checks the codec's hardware
configuration, creates a device and falls back to software if unavailable:

```sh
RLC_VAAPI_DEVICE=/dev/dri/renderD129 cargo run --release --features vaapi -- play movie.mp4
```

Hardware frames are downloaded into CPU-visible YUV and uploaded to wgpu; this
is hardware decode, not zero-copy GPU presentation. NV12 is split into planar
chroma without swscale. The Intel path has an actual H.264 decode/presentation
check; other drivers/codecs and failure-after-initialization cases need testing.

## Configuration and playlists

rlc reads a config but never writes it. Use `--config config.example.toml` for an
explicit file. Default paths are `$XDG_CONFIG_HOME/rlc/config.toml` (falling back
to `~/.config/rlc/config.toml`) on Linux, `%APPDATA%/rlc/config.toml` on Windows,
and `~/Library/Application Support/rlc/config.toml` on macOS. Missing default
config uses defaults; invalid/unknown settings produce an error. See the example
for volume, start-paused, repeat and window dimensions.

`rlc playlist list.m3u` reads a bounded UTF-8 M3U/M3U8 list with relative paths
resolved against the list's directory. Network URLs are rejected. Playback
advances at EOF; Previous/Next controls and the repeat setting select entries.
A bad file is shown as an open error; use Open to recover.

## Windows and macOS

The Rust architecture and device/window libraries are portable, but native
FFmpeg/libass discovery, signing, installers and actual playback on these OSes
have not been tested. New distribution definitions are documented separately. Use native FFmpeg and libass development distributions and
configure their linker/pkg-config paths. Do not advertise these builds as
verified releases until cross-platform CI and playback tests exist.

## Audit and reproducibility

`tools/build-libass.sh` builds the pinned 0.17.5 commit under target for CI on
distros with older packages; it requires autoconf/automake/libtool/nasm and native
font dependency headers. No system install occurs. The renderer checks the
loaded library version and rejects older versions before parsing input. Distro
backports with older version numbers are conservatively rejected.

Staging uses Cargo.lock, generates SPDX license expressions and available license
texts with `tools/license_inventory.py`, and records native versions/build flags.
The tar member order, timestamps, ownership and gzip header are deterministic;
`SOURCE_DATE_EPOCH` defaults to the latest local commit timestamp. This makes
repeated staging from identical inputs comparable. It does not guarantee identical
binaries across compilers, paths, native libraries or different operating systems.

The inventory reports missing notice files for manual review rather than claiming
the bundle is complete. The development FFmpeg package declares GPL-3.0-only and
uses --enable-gpl --enable-version3. RLC source remains LGPL-2.1-or-later; the
redistribution terms of a linked package depend on all components. Shipping needs
complete notices/corresponding-source handling or a reviewed LGPL-only native
build. See DISTRIBUTION.md for the new installer definitions, signing procedures and
remaining release verification work.
