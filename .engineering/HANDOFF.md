# Resume

Read [STATE.md](STATE.md), [TASKS.md](TASKS.md), `git status --short`, then inspect current code and rerun relevant verification. ENG-001 needs hosted CI evidence; no push or release is authorized. ENG-002/003/004 have local passing evidence. Next task: scope ENG-005 against [SEC-02 design](../docs/SEC-02-DESIGN.md), preserving fail-closed native isolation requirements. Keep the existing [ROADMAP.md](../ROADMAP.md) and [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) as canonical planning and architecture records.

Checkpoint `62cb2e0` is local. A genuine first SEC-02 slice could move the `rlc info` demux into a sandboxed child, but must include a packaged runtime, bounded validated IPC, crash/timeout handling and adversarial tests. `rlc info` currently calls `FfmpegDemuxer::open` directly in `apps/rlc/src/main.rs`; a sandboxed preflight followed by in-process parsing is insufficient.
