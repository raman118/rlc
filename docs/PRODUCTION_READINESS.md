# Production readiness audit

Audit started 2026-12-01. Scope: the entire Rust workspace, native boundaries,
CLI/window lifecycle, tests, CI, packaging and benchmark tooling. All audit work
is local; pushing is not authorized. This report distinguishes executed checks,
source-review findings, and unverified release requirements.

## Baseline and scoring

Baseline revision: `5828b71`. About 3,730 implementation lines across eight crates.
Original tests are useful smoke/regression coverage, not a security certification.
Each category is scored 0–10: 0 absent; 2 design only; 4 basic implementation and
smokes; 6 negative/regression automation; 8 sustained independent validation;
10 maintained release evidence across the supported platform matrix. Scores are
engineering judgments, not probabilities of correctness. A release requires no
critical/high unresolved security/reliability issue and actual platform evidence;
a total alone cannot override those gates.

| Category | Initial | Final |
| --- | ---: | ---: |
| Architecture/maintainability | 6 | pending |
| Code quality/FFI | 4 | pending |
| Tests/fuzz/stress | 4 | pending |
| Security | 2 | pending |
| Performance | 3 | pending |
| Concurrency | 5 | pending |
| Playback correctness | 5 | pending |
| Reliability/soak | 3 | pending |
| Compatibility | 2 | pending |
| Release engineering | 3 | pending |
| **Total /100** | **37** | **pending** |

Initial verdict: **NO-GO**. The known CPU gap, Linux-only runtime evidence,
no fuzz/sanitizer campaign, unaudited dependency/license inventory, and native
parser exposure prevent a production claim.

## Reproducible validation

Run `python3 tools/validate.py --output target/validation/baseline` from the repo.
Add `--device --stress 20` for audio-device and repeated seek/queue checks.
Requires stable Rust with clippy/rustfmt, FFmpeg CLI and development libraries,
libass, ALSA development libraries (Linux), pkg-config and libclang. Lockfile is
mandatory. The harness records environment versions, revision, lockfile digest,
commands, exit status, bounded runtime and log digests. It fails on the first
failure. Logs are private ignored artifacts; commit summarized public evidence.
The existing local libclang extraction is auto-detected without system changes.

## Findings register

Severity: Critical = likely arbitrary execution/data loss; High = untrusted-input
access beyond scope or serious persistent availability failure; Medium = bounded
crash/incorrect behavior or major validation gap; Low = maintenance/diagnostics.
No speculative issue is labeled a demonstrated exploit.

| ID | Severity | Finding | Status/evidence |
| --- | --- | --- | --- |
| SEC-01 | High | Canonicalizing the top-level path does not restrict FFmpeg nested protocols/resources. Local media can reference other inputs. | Implemented; validation in progress. |
| SEC-02 | High | Native FFmpeg/libass/font parsing occurs in-process without an OS sandbox or process memory/time isolation. Rust cannot contain a native vulnerability. | Open release blocker. |
| REL-01 | High | Native open/read/seek can hold the UI or prevent worker joins; no interrupt/deadline policy. Special files are accepted. | Partially mitigated; kernel reads/native CPU still not preemptible. |
| REL-02 | Medium | Unchecked PTS arithmetic and zero-rate resampler division can panic in debug or wrap in release. | Saturating PTS arithmetic and audio metadata limits added. |
| REL-03 | Medium | Worker panics are ignored at join and can silently leave remaining workers running. | Worker unwind supervision and persistent failure added. |
| MEM-01 | Medium | GPU upload allocates textures before validating public frame dimensions/strides; device limits not checked. | Public frame validation runs before texture allocation; device limits enforced. |
| REL-04 | Medium | An old callback could retire newly queued seek-generation audio. | Fixed; deterministic generation-preservation regression. |
| SEC-03 | High | Older libass runtimes can contain known ASS memory-safety defects; no minimum version was enforced. | Fixed runtime floor >= 0.17.5; local version is 0.17.5. |
| SEC-04 | High | Native plane slicing assumed allocated planes and positive bounded strides. | Fixed checks before ffmpeg-next::data; missing-plane regression reproduced a panic before the fix. No exploit demonstrated. |
| QA-01 | High | No Windows/macOS runtime validation, sanitizer campaign, measured A/V loopback or prolonged soak. | Open release blockers. |
| PERF-01 | Medium | Previous same-file measurements show substantially higher CPU than mpv/VLC. GPU adapter/backend not controlled. | Rebenchmark and investigate. |
| RELEASE-01 | Medium | Floating CI image/toolchain/actions; no dependency vulnerability/license gate or reproducible package artifact. | Remediation pending. |

## Architecture review

Core types do not expose FFmpeg; separate ownership of demux/audio/video contexts
and bounded media/control queues are good foundations. Player orchestration still
knows FFmpeg parameter types and reconstructs concrete decoders: traits exist but
backend swapping needs a factory/bootstrap abstraction. Do not add a speculative
plugin framework during security fixes. `Player` intentionally stays on one UI
thread through Cell/RefCell; native contexts live on their owning workers. The
callback uses atomics and a single-producer ring; its per-sample atomics/copies are
performance candidates, not yet proven bottlenecks. Packet limits allow roughly
1 GiB across the two 32-entry queues; native allocation occurs before Rust checks.
Frame/subtitle budgets similarly do not constitute a process memory bound.

## Progress

- Read all crate implementations, app lifecycle/control paths, existing tests,
  CI, packaging, benchmark methodology and architecture documentation.
- Added a fail-closed local validation harness. Baseline checks are next.

### Hardening evidence and scope

Baseline `target/validation/baseline/results.json`: all 11 commands passed,
including both feature variants. The new custom AVIO input owns a regular-file
handle, supplies no filename hint, restricts demuxers to self-contained formats,
and sets `protocol_whitelist=NONE`. Regression tests reject concat/HTTP manifests,
directories and /dev/zero and cancel during open. Native I/O polls a cancellation
closure and a ten-second per-operation deadline; player stop and subtitle loader
cancellation reach that closure. This is cooperative, not a hard CPU/kernel I/O
bound. FIFOs/devices are rejected before open, but concurrent hostile filesystem
replacement is not contained. Native parsing still needs an OS sandbox.

Decoded video is checked against device dimensions, finite aspect, checked stride
arithmetic and buffer length before GPU operations. Native decoder `max_pixels`
and `max_samples` options limit ordinary decoder allocations; audio conversion
also validates rates/channels/output capacity. Libass caches now have explicit
limits; raster clipping uses wide coordinate arithmetic. These do not bound all
native allocations or complex ASS rendering time.

Queue budgets were reduced to eight packets per stream, four MiB per packet and
three decoded frames (roughly 64 MiB queued packet payload plus at most about
77 MiB ordinary YUV420 frames). Codec internal buffers/side data are additional.
Rust worker panics trigger stop/error propagation; error state remains observable
on repeated checks. A failed audio stream reset is terminal rather than leaving
an uncommitted seek. Non-UTF8 CLI media paths no longer pass through env::args.

An attempted four-thread decoder configuration broke the existing corruption
regression because error delivery became asynchronous. Restored single-thread
native decoding; retained the strict test and resource-limit options. An early
locked validation also correctly rejected a changed workspace dependency edge
until Cargo.lock was regenerated offline. Neither failure was waived.

RustSec cargo-audit 0.23.0, database revision
`8cfccd2c20916f01964332b40623bc7cb8e1f211` (2026-11-30): zero known vulnerabilities
among 395 lockfile packages, two unmaintained warnings: paste 1.0.15
(RUSTSEC-2024-0436, target-specific graphics dependency) and ttf-parser 0.25.1
(RUSTSEC-2026-0192 via ab_glyph/egui and winit decorations). No advisory is ignored.
No fixed compatible version is indicated by these notices; upstream migration
needs tracking. This scan does not cover installed FFmpeg, libass or GPU drivers.

### Audio generation and native ABI follow-up

Source review found a concrete generation-ordering problem: the old callback
compared ring entries against a cached generation, so a sample published after a
seek could be discarded as obsolete. The callback now observes the head before
loading the active generation and preserves new-generation samples for the new
stream. A deterministic test covers an old callback, stale data, newly published
data, pause and exact queue accounting. PCM output clamps finite amplified values
and converts NaN/infinity to silence. No callback allocation/lock was introduced.

Upstream libass advisories [GHSA-5gf7-wjfm-vmvm](https://github.com/libass/libass/security/advisories/GHSA-5gf7-wjfm-vmvm)
and [GHSA-pjjp-65r7-ppgm](https://github.com/libass/libass/security/advisories/GHSA-pjjp-65r7-ppgm)
identify 0.17.5 as patched. RLC now rejects older runtime versions before parsing
subtitles and validates public SubtitleSource budgets/timestamp sums before FFI.
No exploit in the installed 0.17.5 library was demonstrated. A test compiles a C
layout probe against the actual ASS_Image header and compares size, alignment and
all used field offsets with Rust. This validates the local ABI, not Windows ABI.

Config and playlist readers also reject non-regular inputs before opening them.
Cooperative deadlines still cannot preempt kernel filesystem stalls, decoder CPU
loops or font-provider stalls; full process isolation remains necessary.

### Native plane boundary regression

A new missing-plane test failed on the pre-fix code inside ffmpeg-next::data
(`out of bounds`), then passed after the fix. The wrapper converts native signed
linesizes to usize and constructs slices from stride × height. RLC now rejects
missing planes, negative/oversized stride encodings and copy budgets before
calling data(), and checks scaler output too. A separate regression exercises
usize::MAX, short strides and over-budget planes. Negative-stride inputs are
rejected, not vertically normalized. This avoids adding new unsafe code.

### Latest fuzz failure — investigation in progress

The final ASS fuzz rerun **failed** with libFuzzer exit 71: observed RSS 1626 MiB
exceeded the unchanged 1024 MiB limit. Artifact:
`oom-2cea00927c92df5253edf6fed84fd6d0a1528b90` (ignored local fuzz/artifacts/ass).
This supersedes the earlier 3,000-case passing ASS smoke. Root cause and
single-input reproducibility are under investigation; do not treat this as a
proven native leak or a passing fuzz campaign. This is an explicit NO-GO blocker.

The user subsequently authorized pushing this audit branch. Local commits are
being published for review; this does not authorize merging or a release.
