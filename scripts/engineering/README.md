# Engineering commands

The existing `tools/validate.py` is the workspace verification harness. Run `python3 tools/validate.py --output target/validation/<name>` for the full local gate. CI, fuzz and packaging commands are documented in `docs/DEVELOPMENT.md` and their respective workflows; keep their implementations there.

The queue is local and ignored by Git. Contributors can use the [roadmap](../../docs/ROADMAP.md) and [production readiness audit](../../docs/PRODUCTION_READINESS.md) from a fresh checkout.

`python3 scripts/engineering/tasks.py next` reads the persistent Markdown queue and returns the first eligible task in the scope order in `AGENTS.md`. Within a scope it uses the task priority, then queue order. `READY` and `IN_PROGRESS` are eligible once every dependency is `DONE`. Security-scope tasks require separate review and stay outside automatic selection.

```sh
python3 scripts/engineering/tasks.py block-policy TASK-ID --restriction 'Specific platform restriction' --unresolved 'Remaining acceptance requirements'
python3 scripts/engineering/tasks.py defer TASK-ID --reason 'Requires separate review before continuation.' --unresolved 'Remaining acceptance requirements'
python3 scripts/engineering/tasks.py next
```

The orchestrator records decisions in `.engineering/TASKS.md`. Each command preserves existing evidence. After a platform safety restriction, stop that task and continue with the next eligible task. Platform restrictions, deliberate deferrals and ordinary blockers have separate statuses. The queue commands leave verification requirements in place.
