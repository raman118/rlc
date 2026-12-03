# Engineering state

As of 2026-12-03, RLC is a development preview. The repository and executed checks are authoritative; [production readiness](../docs/PRODUCTION_READINESS.md) remains NO-GO.

Current work follows the permitted development scope in [AGENTS.md](../AGENTS.md). Use `python3 scripts/engineering/tasks.py next` to choose eligible work from the persistent queue. The polished Liquid Glass surfaces have Linux X11 and Wayland runtime evidence. Flatpak playback also has local runtime evidence. No task in the current queue is eligible for automatic continuation. Linux screen-reader support and Windows/macOS runtime testing remain blocked by dependency and platform availability, respectively.

ENG-001, ENG-005 and REL-05 are `DEFERRED` pending separate review. Preserve their implementations and verified evidence. Linux x86-64 `rlc info` uses the isolated worker and passed native and Flatpak package smoke tests. Playback and subtitle isolation, the Windows profile and hosted sandbox execution remain pending.

Architecture: [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md). Product scope: [README.md](../README.md), [ROADMAP.md](../ROADMAP.md). Verification: [VERIFICATION.md](VERIFICATION.md). Queue: [TASKS.md](TASKS.md).
