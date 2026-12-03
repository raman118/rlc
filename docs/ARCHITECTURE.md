# rlc architecture

Status: Linux playback, controls, subtitles and optional VAAPI have execution
evidence, followed by production hardening and distribution tooling. Production
release remains NO-GO; cross-platform playback remains unverified. The named phase
sections below retain historical design/evidence; audit follow-ups describe current
bounds. See the documentation index and roadmap for contributor navigation.
rlc is an original Rust media player inspired by VLC architecture, not a port.
VLC source is read-only reference; do not copy or mechanically translate it.
Project license: LGPL-2.1-or-later (see LICENSE and workspace Cargo metadata).

## Scope and dependencies

Linux first, with portable interfaces for Windows and macOS. Local audio/video,
seek, pause, volume, and subtitles are the initial product scope.
The workspace uses edition 2021 and is validated with stable Rust 1.100.0.
FFmpeg stays behind Demuxer and Decoder traits; ffmpeg-next 9.1 is the implemented
backend and has built/run against this machine's FFmpeg 9. Distribution tooling
builds its own pinned shared LGPL FFmpeg rather than shipping the host build.
No ffmpeg-the-third backend is implemented.

Keep cpal, winit + wgpu, thiserror in libraries, anyhow in the binary, and tracing.
swresample implements channel/sample format/rate conversion; rubato is not used.
Symphonia was evaluated in Phase 3 and remains a possible future backend, not an
implemented feature. egui provides the current controls in the winit/wgpu window.

## Crate boundaries

- rlc-core: backend-independent stream IDs, signed timestamps and rational time
  bases, Packet/Frame metadata, MediaClock, PlayerState, commands/events, errors.
- rlc-demux: Demuxer trait, probing, stream discovery, packet reads, seeking;
  one worker owns the format context.
- rlc-codec: Decoder traits and FFmpeg adapters; separate audio/video workers
  own their respective contexts, receive packets, drain and flush explicitly.
- rlc-audio: resampling, device negotiation, bounded sample ring, cpal callback,
  volume and device timing observations.
- rlc-video: plane uploads, YUV-to-RGB shader, aspect ratio and presentation;
  preserve plane strides and color range/matrix metadata.
- rlc-player: state machine, worker lifecycle, stream selection, synchronization,
  queue budgets, error handling and command coordination.
- rlc-subs: subtitle timelines, parsers, embedded/external track handling and
  rendering hooks; no dependency on the player orchestration.
- apps/rlc: CLI, main-thread window event loop, input mapping and egui controls.

Dependencies point toward core; player composes the backend crates. Core must
not expose FFmpeg types. Backend packets own their FFmpeg payload and preserve timing metadata; decoded
video frames own checked plane buffers. FFmpeg codec parameters currently cross
the demux/codec adapter boundary, while core remains backend-independent. Traits cover actual backend needs, not a VLC plugin
system. Any FFI unsafe code must be isolated and documented.

## Data flow and control

Current pipeline (the phase-history sections below retain earlier budgets):

```mermaid
flowchart LR
    File[Local regular file] --> Demux[Demux worker]
    Demux --> AQ[Audio packets: capacity 8]
    Demux --> VQ[Video packets: capacity 8]
    AQ --> Audio[Audio decode and resample worker]
    Audio --> PCM[Bounded PCM ring]
    PCM --> Device[cpal callback and device]
    VQ --> Video[Video decode worker]
    Video --> Frames[Video frames: capacity 3]
    Frames --> Window[Window thread: schedule and render]
    Device -. Clock observations .-> Window
    Controls[Player controls: capacity 8] --> Demux
```

Local file -> demux worker -> bounded audio/video packet queues -> separate
codec workers -> bounded PCM ring / bounded video-frame queue -> outputs.
The main thread services window events and video presentation. No unbounded
queues. Bound packet buffering by bytes as well as count; bound PCM by duration
and video by frame count/bytes. Set initial budgets in the playback phases,
then measure stalls, latency and memory before tuning them.

Player commands travel separately from media data. Full packet queues must not
prevent seek, stop or shutdown: workers need interruptible sends and control
checks. The implemented command channel has capacity eight; seek uses nonblocking send
and returns an error when full, rather than coalescing requests. Atomic stop
observations also allow workers to exit when queues are full. Never block the audio callback: no
allocation, locking, logging, resampling or decoder work there. On underrun,
write silence and report it through bounded/atomic observations.

The exposed PlayerState values are Playing, Paused, Draining, Ended and Error.
Opening is synchronous; the application represents empty startup with no Player.
Seeking preserves the pause selection and changes the generation rather than
exposing a separate Seeking state. EOF enters Ended after queues and the estimated
audio tail drain. Drop cancels work and joins workers. The UI uses player control
methods and observations rather than mutating codecs.

## Clock and synchronization

Store timestamps with explicit time bases, preserve unknown PTS and negative
start times, and use checked conversion to a common signed media timeline.
Use audio as master when present. Estimate audible position from consumed media
samples and output latency/device callback timing, not demux progress or samples
merely enqueued. Silence during underrun does not count as consumed media.
Freeze the clock on pause; resume by rebasing the monotonic anchor. Video-only
playback uses a monotonic master. Audio ending before video needs a continuous
handoff to that master.

Schedule video PTS against the master: hold the current frame when early, drop
sufficiently late frames to catch up, and log signed drift and drop counts.
Thresholds will be measured and tested rather than copied from VLC. Audio drift
correction must remain separate from video scheduling; begin with accurate
sample/latency accounting before adding adaptive resampling.

## Seek, discontinuities and EOF

Each seek/track change increments a generation carried by packets, frames and
PCM blocks. Cancel blocked production, quiesce consumers, clear output queues,
flush codecs/resampler, seek demux to a preceding keyframe and acknowledge the
new generation before resuming. Decode preroll, discard video before target and
trim audio to target. Consumers reject obsolete generations, including partially
consumed PCM. Already submitted hardware samples cannot be retracted merely by
clearing the ring: reset/drain the device as supported and explicitly measure
residual latency. Never claim stale-audio-free seeking without testing it.

EOF is distinct from error: drain codecs, then resampler, then output buffers.
Corrupt packets may be skipped with diagnostics where the backend permits;
unrecoverable I/O/device failures become player events. Shutdown must wake all
blocked workers. Subtitle cues obey the same seek generation and media clock.

## Validation

Use deterministic clock/state tests with synthetic time, bounded queue and
cancellation tests, generated FFmpeg samples, and measured playback checks.
Test pause/resume, repeated seeks while full/paused, EOF, missing PTS, nonzero
start times, audio-only/video-only media, unequal track lengths, device underrun,
and corrupt input. Keep automated assertions distinct from manual observation.
See PHASE-PLAN.md for delivery gates and RECON.md for this machine's evidence.

## Phase 3 implementation and evidence

The demux worker feeds a 32-packet queue with a 16 MiB per-packet ceiling. The
audio worker decodes and resamples into a half-second single-producer/consumer
ring (rtrb). cpal 0.16 supplies portable device output, with f32/i16/u16 device
formats. Controls use a separate bounded channel; blocking sends and ring writes
check cancellation. The callback discards old generations, applies volume,
outputs silence on underrun, and observes device timestamp latency with atomics.
Clock position is currently updated once per callback; finer audible-time
interpolation and hardware-tail EOF/seek handling belong to Phase 5.

The generated-device smoke test ran successfully: position advances, stays
frozen on pause, seeks while paused, resumes and reaches EOF. It initially
found an unspecified WAV channel layout causing swresample Input changed; the
resampler now supplies the default layout on the input frame as well as context.
A deterministic 44.1-to-48k stereo conversion/drain test checks sample duration.
No claim is made about subjective listening or zero residual hardware latency.

Evaluated symphonia 0.6.1 metadata via cargo info: pure Rust, MPL-2.0, Rust 1.85
minimum, with PCM/FLAC/Vorbis/ADPCM and WAV/Ogg/Matroska defaults, optional
AAC/ALAC/MP3/MP4 support. It would need its own packet/parameter adapter and
seek tests; it cannot provide the required video decoder. Keep it an optional
future backend rather than a second initial audio pipeline.
Reference: https://docs.rs/symphonia/0.6.1/.

## Phase 4 presentation

A dedicated video worker decodes to an eight-frame bounded queue. The window
thread presents due frames against audio observations; video-only files use a
monotonic anchor. Early frames wait, late frames drop when a newer frame is
queued, and the current GPU texture repeats between frames. Metrics expose
signed frame drift and drops. Hardware-tail clock handoff remains Phase 5 work.

The renderer uploads 8-bit YUV420 planes with original strides into R8 textures;
WGSL converts limited/full-range BT.601/709/2020 and fits display aspect ratio.
Other pixel formats currently use an explicit swscale-to-YUV420 fallback. HDR
tone mapping and color-managed display output are not implemented. The initial
wgpu 27 + winit 0.30 versions are selected to match the egui 0.33 integration
planned next, rather than combining incompatible graphics crate generations.

Actual window tests: a three-second 320x180 MPEG-4/AAC Matroska sample
presented all 90 frames and reached EOF. A two-second video-only sample
presented 50 frames. Both exited successfully after fixes. The first test
exposed an audio-clock EOF stall; added continuous monotonic handoff when the
audio ring drains. A first video-only shutdown produced SIGSEGV in Wayland
through Mesa EGL termination while dropping renderer resources after winit's
event loop. coredumpctl confirmed that call chain and no OOM evidence was found.
Dropping player/renderer/window in ApplicationHandler::exiting while the native
display is alive fixed the observed shutdown. Also restrict surface selection
to ordinary 8-bit formats to avoid requesting an unenabled 16-bit format feature.
These are runtime smoke checks, not subjective image-quality measurements.

## Phase 5 hardening

Core now provides a tested monotonic MediaClock, presentation decisions and
player states. Audio observations use the first callback sample and device
latency; the player interpolates between callbacks and freezes on pause. During
audio gaps or a shorter audio track, video can continue on a monotonic timeline.
Clock updates cannot reverse presentation time except at explicit seek.

EOF markers carry generations rather than booleans, preventing an old worker's
EOF completion from marking a new seek ended. Pause permits one seek preview
frame. Software data is generation-filtered at consumers; the audio stream is
closed/reopened on seek to discard submitted buffers, returning its unique ring
consumer via a destruction-time lease. No callback locks/allocations were added.
Hardware/driver residual latency is not loopback-measured. EOF waits for the
observed device tail plus a safety interval. Audio track selection reconstructs
the decoder from that stream's parameters and resets the shared seek timeline.

Deterministic tests cover signed clock anchoring and presentation thresholds.
Generated video stress tests fill queues, repeat forward/backward seeks while
paused, assert new-generation previews and target timestamps, and reach EOF.
Explicit real-device tests pass pause/seek and multi-rate audio track switching
with audio shorter than video. A corrupt MPEG-4 packet test checks recovery after
flush. Native FFmpeg invalid-data errors are recoverable; other errors remain
visible failures. Packet queues remain bounded and decoded frame dimensions
are limited before fallback conversion to constrain memory.

## Phase 6 controls

apps/rlc composites egui over the video render pass with matching wgpu 27 /
egui 0.33 APIs. UI actions submit existing player commands; seeking commits on
drag release. Keyboard handling respects egui input capture. File drop/path
opening tears down the old pipeline before opening the new file, and open
errors are displayed in the window. The window stays open at EOF for replay;
--exit-at-eof supports timed smoke tests. Subtitle selection UI stores a track
choice; Phase 7 attaches actual subtitle loading/rendering.

Ran the egui/wgpu window, captured and inspected its output, clicked Replay,
and inspected the two-audio-track dropdown under X11. Also ran the Wayland
--exit-at-eof smoke path. Formatting, strict clippy and tests pass. The visual
check found elapsed time advancing beyond EOF; known-duration position is now
clamped. Full desktop automation coverage (including file drag) is not claimed.

## Liquid Glass presentation

winit retains platform window decorations and delegates fullscreen to the
window manager. egui owns the welcome screen, controls, dialogs, menus and
playlist. The wgpu video pass still presents the aspect-fitted YUV image before
compositing UI. Window input becomes player actions through the application
boundary. Playback rates from 0.5× to 2× advance the existing media clock and
consume whole interleaved PCM frames at the requested rate, with pitch shifting.

Glass uses a 48×28 texture sampled from the checked YUV planes at up to 8 Hz
while needed. The CPU blurs the coarse sample, and the existing egui/wgpu pass
draws a bounded rounded mesh with adaptive tint, edge displacement and rim
lighting over the video. This path uses the existing GPU pipeline and has no
readback, full-window blur pass, or second upload of the decoded frame. Reduced
transparency and high contrast bypass sampling. Idle welcome redraws are driven
by input and animation deadlines. The permanent design standard lives in the
[project skill](../.agents/skills/rlc-liquid-glass/SKILL.md).

## Phase 7 subtitles

rlc-subs parses UTF-8 SRT (including BOM, CRLF, multiline/overlapping cues),
converts it to an ASS timeline, and delegates ASS/SSA script/style/shaping to
libass. An isolated FFI module owns native handles and copies only valid image
rows into premultiplied RGBA. The rest of the subtitle crate denies unsafe.
Public ABI declarations follow libass ass.h; the small raw layer avoids the
examined libass 0.2 safe wrapper's consuming-track render API and self-referential
handle lifetimes. No VLC code is used.

A single loader worker has bounded request/result channels and cancellation
tokens. Selecting an embedded track scans a separate demux context without
decoding video/audio, collecting at most 16 MiB / 50,000 text events plus fonts.
This can take time on large files; loading stays off the UI/playback workers.
ASS codec headers, packet timestamps/durations and font attachments are retained.
The immutable loaded timeline is rendered against the current player position,
so backward seeks re-evaluate cues without stale queued text. Switching sources
clears the previous raster immediately. Sparse missing-duration embedded text
uses a documented two-second fallback; bitmap subtitle codecs are rejected.

Tests generate a Matroska file with embedded SRT and ASS, exercise those plus
external SRT/ASS, assert no raster before/after a cue and a raster after seeking
back into it, and test cancellation/invalid input. Native libass render tests
and strict workspace checks pass. Ran and visually inspected an actual window
with a visible external subtitle over video. SSA relies on libass format support;
no dedicated legacy SSA fixture or exhaustive ASS conformance suite was run.

## Phase 8 polish and real media

The optional Linux vaapi feature checks FFmpeg codec hardware configurations,
creates a device, selects VAAPI when offered, and downloads decoded frames into
owned software frames for presentation. Device/codec initialization failures
fall back to software. FFI is isolated in rlc-codec/vaapi.rs. NV12 chroma is
split into planar data without CPU color conversion. The Intel renderD129 path
actually decoded/downloaded/presented 240 H.264 frames with zero reported drops.
This is not zero-copy and does not establish support for every VAAPI codec/GPU.

Config is read from an explicit path or the platform config directory; the app
never persists config. Validation rejects unknown fields and out-of-range values.
M3U/M3U8 playlists are bounded to 1 MiB/5000 local paths, resolve relative paths
against the playlist directory, and support EOF advance, manual navigation and
repeat. Packaging stages an executable/license/docs/desktop entry under target
and archives it without installation. See PACKAGING.md.

Opt-in tests on user-provided 1920x1080p30 and 1552x840p24 H.264/AAC originals
checked opening, a paused seek near EOF, new-generation preview timestamp bounds,
resume and completion. These exercised short beginning/end portions, not entire
lectures or subjective lip-sync assessment. Separate generated fixtures cover
ordinary playback, track switches, corruption, subtitle timing and queue stress.
The same-file comparison uses a copied 15-second lecture segment; media and
window snapshots remain ignored under target. See BENCHMARKS.md for measurements
and limitations. The initial VLC diagnostic run unexpectedly wrote its default
media-library file outside the workspace; subsequent runs set XDG config/data/
cache directories under target and disable the media library.

Final local validation: cargo fmt, cargo clippy -- -D warnings, cargo test,
feature-enabled clippy/test, explicitly invoked device tests, real original-file
tests and a two-entry auto-advancing playlist smoke run pass. Built and ran the
staged binary's version command, validated the desktop entry, listed the staged
archive, and found no missing shared-library dependencies via ldd. A direct
original-video window was captured/inspected and keyboard controls exercised.
The playlist run also exposed an unsupported MPEG-4 VAAPI profile; software
fallback completed playback. Format negotiation now avoids selecting unrelated
CUDA/VDPAU formats after a VAAPI failure, with a regression test for that list.
Hosted CI results are distinct from local checks.


## Production audit follow-up

Current input uses an owned regular-file custom AVIO stream, no filename URL,
no secondary FFmpeg protocols, a self-contained format allowlist and cooperative
operation deadlines/cancellation. Packet queues now hold eight entries of at
most four MiB per stream; the decoded video queue holds three frames. Native
plane buffers are checked before slice construction and public frame contracts
before GPU allocation. These override the historical Phase 3/4 queue sizes above.

Worker Rust panics produce persistent errors and stop the pipeline. Audio
callbacks preserve new-generation samples during seek, clip finite output and
silence non-finite PCM. Subtitle FFI validates sources, checks runtime libass
>=0.17.5 and has a C/Rust layout regression. Linux x86-64 `rlc info` uses the
bounded metadata worker described in [SEC-02-DESIGN.md](SEC-02-DESIGN.md).
Playback and subtitle isolation, hard native budgets for those paths and
cross-platform runtime verification remain open. See PRODUCTION_READINESS.md
for evidence and the NO-GO release decision.

## Distribution boundary

`packaging/` builds shared LGPL FFmpeg/libass prefixes, stages platform-native
libraries, and creates packages without changing the crate dependency graph.
The binary's `gui [file]` entry supports empty startup and desktop Open With;
Windows has a console-free Rust launcher and macOS a Swift document-event shell.
Platform shells start the same Rust player process. Original icons, file
associations, AppStream metadata and installer ownership manifests stay outside
the media pipeline. See [DISTRIBUTION.md](DISTRIBUTION.md) for native dependency
policies, automated build workflows and the limits of platform verification.

The desktop installer consumes the same staged Linux payload as DEB/RPM and
Pacman packages. Its ownership manifest, rollback and scoped MIME cache update
are outside the media pipeline. Repository generation stages APT/DNF/Pacman
metadata without hosting it; the release workflow still requires authorization.
