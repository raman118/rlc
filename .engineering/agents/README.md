# Engineering responsibilities

Orchestrator maintains [TASKS.md](../TASKS.md); architect maintains existing architecture/specification; developer makes scoped changes; test engineer verifies regressions; security engineer reviews native/unsafe boundaries; performance engineer measures before tuning; reviewer checks the diff against acceptance criteria; release engineer owns CI and packaging gates. Use native subagents when available and requested; otherwise record sequential role review. No independent review is claimed unless performed.

Every role follows the scope and blocker recovery protocol in [AGENTS.md](../../AGENTS.md). If a platform safety restriction applies, stop the affected task and report the restriction and unresolved requirements to the orchestrator for recording. Continue with the next eligible task from the [engineering queue command](../../scripts/engineering/README.md).
