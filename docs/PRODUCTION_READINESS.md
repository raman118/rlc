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
| SEC-01 | High | Canonicalizing the top-level path does not restrict FFmpeg nested protocols/resources. Local media can reference other inputs. | Source-confirmed; remediation pending. |
| SEC-02 | High | Native FFmpeg/libass/font parsing occurs in-process without an OS sandbox or process memory/time isolation. Rust cannot contain a native vulnerability. | Open release blocker. |
| REL-01 | High | Native open/read/seek can hold the UI or prevent worker joins; no interrupt/deadline policy. Special files are accepted. | Source-confirmed; remediation pending. |
| REL-02 | Medium | Unchecked PTS arithmetic and zero-rate resampler division can panic in debug or wrap in release. | Source-confirmed; regression pending. |
| REL-03 | Medium | Worker panics are ignored at join and can silently leave remaining workers running. | Source-confirmed; remediation pending. |
| MEM-01 | Medium | GPU upload allocates textures before validating public frame dimensions/strides; device limits not checked. | Source-confirmed; remediation pending. |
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
