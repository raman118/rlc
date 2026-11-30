# Linux playback baseline

Measured on 2026-12-01 (Asia/Kolkata), on a Core i7-13620H (16 logical CPUs),
23 GiB RAM, Intel Raptor Lake-P UHD and NVIDIA RTX 5050 Mobile. Rust 1.100,
FFmpeg 9.0.2 / libavcodec 63.1.102, libass 0.17.5, mpv 0.41.0 and VLC 3.0.24.
rlc used optimized release builds with and without the vaapi feature.

Input: the same stream-copied 15.088-second, 1920x1080, 30 fps H.264/AAC segment
from a user-provided lecture (452 video frames). Media is private test input,
not committed. It was copied under ignored target/; originals were read only.

| Player | Median CPU | CPU range (3 runs) | Median peak RSS (MiB) | Reported drops, each run |
| --- | ---: | ---: | ---: | --- |
| rlc-software | 107.24% | 107.21–107.39% | 205.8 | 0 / 0 / 0 |
| mpv-software | 32.78% | 32.50–36.02% | 681.6 | 0 / 0 / 0 |
| vlc-software | 29.22% | 27.50–29.47% | 266.8 | 0 / 0 / 0 |
| rlc-vaapi | 108.93% | 108.62–110.32% | 213.2 | 0 / 0 / 0 |

CPU = (process user + system seconds) / elapsed wall seconds × 100. 100% means
one fully occupied logical CPU, not the whole machine. All twelve processes
exited successfully. [Raw measurements](benchmarks/linux-2026-12-01.json) retain
elapsed time, CPU times, peak RSS and exit/completion evidence for each run.

rlc currently consumes substantially more CPU than mpv and VLC on this sample.
VAAPI did not lower its total CPU use in these runs. Hardware decode itself was
verified separately: the Intel /dev/dri/renderD129 path downloaded and presented
240 hardware-decoded frames on a generated H.264 sample. Hardware frames are
still downloaded into CPU-visible memory, split/copied and uploaded to wgpu.
A profiler is needed to identify the actual CPU bottleneck; these measurements
alone do not establish its cause.

## Method and limits

Three sequential passes ran rlc software, mpv software, VLC software, and rlc
VAAPI, in that order. Software runs explicitly disabled native hardware decode.
All players opened real video windows through XWayland at a requested 960x540
size, with audio output and about 20% volume. mpv used Vulkan/gpu-next and VLC
used OpenGL; rlc used wgpu's automatic adapter. Rendering adapters were not
pinned or independently identified. This is an initial desktop baseline, not a
controlled renderer or cross-machine ranking. Startup/shutdown, plugin scanning,
cache effects, and the normal desktop session are included. The window manager
can change actual window dimensions; display refresh/presentation behavior also
differs by player.

rlc reports its scheduled-frame drop counter at EOF; mpv retains frame-drop-count
until end-file through a Lua observer; VLC reports the last RC frames-lost
counter sampled before EOF. These counters differ in scope and VLC's last
sample may precede the last fraction of a second. Zero counters do not prove
identical presentation timing or subjective lip sync. No hardware audio loopback
or frame-by-frame image-quality measurement was performed.

VLC was not installed initially. Native Arch packages were extracted into
ignored target/vlc-benchmark, with plugin and shared-library paths set for the
comparison. Benchmarks direct XDG config/data/cache and shader cache into the
output directory and disable user configuration/media-library persistence.
One earlier diagnostic invocation had already written VLC's default media-library
file outside the workspace; subsequent runs used the isolated paths.

## Reproduce

Use any local file, or create a short stream-copy clip inside the workspace:

```sh
ffmpeg -i /path/to/local-video.mp4 -t 15 -map 0:v:0 -map 0:a:0 -c copy target/clip.mp4
cargo build --release -p rlc
cp target/release/rlc target/rlc-software
cargo build --release -p rlc --features vaapi
RLC_VAAPI_DEVICE=/dev/dri/renderD129 python3 tools/benchmark.py target/clip.mp4 \
  --vlc /path/to/vlc --rlc-vaapi target/release/rlc --runs 3
```

The script uses Python's os.wait4 for per-process CPU and peak RSS, Linux native
windows and ffprobe. For an extracted VLC runtime, set LD_LIBRARY_PATH to its
usr/lib and usr/lib/vlc directories and VLC_PLUGIN_PATH to usr/lib/vlc/plugins.
All generated clips, logs, timing files and caches remain under target/.

The measurements precede the final format-negotiation fallback guard for
unsupported VAAPI profiles; the measured H.264 path is unchanged by that guard.


## Production audit comparison

The later matched Intel/OpenGL comparison, failed-pass handling and raw data are
in [PRODUCTION_READINESS.md](PRODUCTION_READINESS.md#final-matched-playback-benchmark).
It supersedes the uncontrolled adapter/backend baseline for that configuration;
it does not establish a code-only speedup.
