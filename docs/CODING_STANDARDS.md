# Coding and review standards

Use stable Rust, the workspace's edition 2021 and ordinary Cargo tools. Prefer
small ownership boundaries and explicit errors to generic frameworks. Apply
rustfmt, run Clippy with warnings denied, and update documentation alongside code.
Generated files and media go under `target/`, not in source directories.

Libraries use `thiserror`/`rlc_core::MediaError`; the application uses `anyhow` with
operation context. Preserve recoverable error distinctions, propagate failures,
and show useful user-facing diagnostics. Do not add `unwrap` to user-controlled
paths or native resource handling. Tests may unwrap setup/results when a failure
should terminate the test. Do not silently convert failures into success.

Keep backend-independent contracts in rlc-core and FFmpeg behind the demux/codec
interfaces. Player orchestration owns lifecycle and synchronization; UI code
submits actions. Audio callbacks must avoid blocking, allocation, logging and
resampling. New queues need explicit bounds and cancellation behavior. Explain
atomic ordering and lifetime assumptions when they are material; never use an
unbounded queue to bypass a backpressure problem.

Use signed media timestamps with explicit time bases and checked size arithmetic.
Preserve seek generations through packets, frames and PCM. Review flush, EOF,
preroll and shutdown paths when changing control flow. Tests should exercise
observable behavior and regressions, not duplicate implementation expressions.
Use generated fixtures; device/display tests remain opt-in and accurately named.

No unsafe code outside a necessary, isolated FFI boundary. Each unsafe operation
needs a safety comment covering ownership, lifetime, layout and bounds as relevant.
Maintain native layout/version checks and resource destruction order. New FFI or
parser work needs additional review and malformed-input/resource-limit evidence.
Do not confuse checked buffer dimensions with a sandbox for native decoders.

Dependencies need a concrete purpose, compatible license, reviewed provenance and
maintenance evaluation. Keep Cargo.lock committed. Prefer existing libraries
before adding overlapping functionality. Native changes must review actual build
flags, replaceability, notices and corresponding sources; SPDX metadata alone is
not redistribution compliance. Do not copy or mechanically translate VLC code.

Use tracing for diagnostics; keep expensive/high-volume work out of callbacks.
Avoid recording secrets, full user media paths or private subtitle text in normal
logs. State test conditions and limitations when reporting performance or sync.
Changes affecting user behavior belong in CHANGELOG.md's Unreleased section;
API changes need rustdoc and the [API guide](API.md) when the usage contract changes.
Python tooling should use subprocess argument lists, bounded network/process
waits, parsed JSON inputs and explicit opt-in remote mutations. Never interpolate
issue titles/bodies into shell scripts or run contributor code with write tokens.
