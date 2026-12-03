# Troubleshooting

Start with `rlc --version`, installation method, OS and architecture. See the
[release limitations](../RELEASE_NOTES.md#known-limitations), [community
channels](COMMUNITY.md) and [security reporting policy](../SECURITY.md).

## Installing or opening RLC

- If the package manager reports a missing dependency, compare the package’s
  runtime requirements with those of your distribution. Check that you received
  the package for your architecture and verify its checksum.
- If RLC is missing from **Open With**, check whether your installation method
  registers a desktop entry. An AppImage or extracted tarball can be launched
  directly. See [installation methods](DISTRIBUTION.md#linux).
- If a local AppImage reports a missing GLIBC or GLIBCXX version, check the
  baseline in its Linux build metadata. Earlier local artifacts required glibc
  2.44. Use a build for your distribution’s runtime.

## Build or loader errors

- **FFmpeg/pkg-config not found:** confirm development headers and pkg-config
  files for avcodec, avformat, avutil, swresample and swscale. `ffmpeg -version`
  describes the CLI's build; it does not prove which libraries RLC linked.
- **libclang or resource headers missing:** install a matching libclang/header
  set and use `LIBCLANG_PATH` if discovery fails. Avoid mixing an unrelated
  compiler's builtin headers with libclang.
- **libass too old or missing:** runtime requires >= 0.17.5. Follow the developer
  guide's pinned helper and scoped PKG_CONFIG_PATH/LIBRARY_PATH/loader environment.
- **System ffmpeg reports undefined symbols:** remove distribution-specific
  LD_LIBRARY_PATH/DYLD_LIBRARY_PATH from the CLI's environment. The reduced
  bundled FFmpeg build may share a SONAME with a system build that needs more
  symbols. Do not install the reduced prefix globally.

## Playback and controls

If a file fails to open, confirm that it still exists, that your user can read
it and that its [container and codec](MEDIA_FORMATS.md) are in scope.
`rlc info FILE` tests probing without opening a window or audio device.
If it reports a sandbox startup error on Linux, check that Bubblewrap and
unprivileged user namespaces are available for a native package, or that the
Flatpak session portal is available for the Flatpak bundle.

For a window/GPU failure, check that a display session and compatible graphics
backend are available. For audio failure, check the default device and your OS's
audio service. RLC currently does not provide an audio output-device chooser.
An early audio failure can prevent A/V playback from opening. Record the error;
do not assume disabling validation or globally changing drivers will fix it.

If shortcuts appear inactive, leave the path field so it no longer captures
keyboard input. For subtitles, verify text format/encoding, cue times, selected
track and fonts. Bitmap tracks and HDR tone mapping are not implemented. Large
embedded subtitle scans may take time; wait for the visible result or error.
Terminal `audio` playback does not apply parsed config defaults to its controls.

RLC reports scheduling drift and due-frame drops, not physical display/audio
loopback accuracy. A log showing zero drops does not prove lip-sync correctness.
See [benchmarks](BENCHMARKS.md) for measurement conditions rather than comparing
numbers from different files or hardware.

## Useful diagnostics

```sh
rlc --version
rlc info /path/to/media.mkv
# Review and sanitize the resulting log before sharing it.
RUST_LOG=rlc=info RUST_BACKTRACE=1 rlc play /path/to/media.mkv --exit-at-eof
```

Logs and backtraces can contain local paths and other private information. If
sharing a build report, also include rustc/cargo versions, FFmpeg/libass versions,
feature flags, GPU/audio details and precise reproduction steps. Prefer a tiny
fixture generated with FFmpeg lavfi to redistributing personal media. Do not
upload crash dumps or private clips by default. A suspected memory-safety/security
issue belongs in the private reporting process, including its current limitations.

For CI failures, check whether compilation, tests, dependency health, runtime
requirements or CI infrastructure produced the failure. The [engineering
record](PRODUCTION_READINESS.md#linux-verification-follow-up-2026-12-04) tracks the checks and their results.
