# Roadmap

RLC aims to be a usable local desktop media player with a small maintainable
pipeline. This roadmap is a planning order, not a delivery-date or platform-support
promise. [Production readiness](PRODUCTION_READINESS.md) is the detailed
engineering backlog; [distribution](DISTRIBUTION.md) owns package status.
Historical implementation phases remain in [PHASE-PLAN.md](PHASE-PLAN.md).

| Priority | Workstream | Acceptance evidence |
| --- | --- | --- |
| First | Native media parsing containment and subtitle resource investigation | Enforced process/resource limits and sustained instrumented malformed-input campaigns; original failing evidence retained. |
| First | Dependency and distributor compliance | Unwaived health checks pass; exact notices/corresponding sources reviewed for each artifact. |
| First | Community and repository activation | Verified private security/conduct routes, review protections and metadata; no claims that local config has activated GitHub features. |
| Next | Playback reliability | Measured A/V loopback, long soak/failure injection, device hotplug, VFR/nonzero/missing timestamps and recovery coverage. |
| Next | Cross-platform distribution | Native Windows, Intel macOS and ARM macOS playback/seek/subtitle/install/uninstall evidence; Flatpak execution; clean-machine checks and authorized signing. |
| Later | Performance and UX | Profile CPU/GPU/allocations, reduce idle redraw costs, assess zero-copy decode/presentation and accessible controls against reproducible measurements. |
| Later | Optional backends and formats | Evaluate a pure Rust audio backend or more formats only with explicit scope, timing/seek tests, maintenance and license review. |

No current commitment covers streaming/network media, DVD/Blu-ray navigation,
bitmap subtitles, HDR tone mapping or VLC feature parity. New proposals should
explain user value and testability before increasing that scope.

Milestone definitions live in [`.github/milestones.json`](../.github/milestones.json); they are proposed until
created on GitHub. The [planning guide](PROJECT_MANAGEMENT.md) defines issue
classification, acceptance criteria and newcomer task selection. Priorities and
milestones change through ordinary reviewed decisions under governance.
