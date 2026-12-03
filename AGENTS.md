# CLAUDE.md

Behavioral guidelines to reduce common LLM coding mistakes. Merge with project-specific instructions as needed.

**Tradeoff:** These guidelines bias toward caution over speed. For trivial tasks, use judgment.

## 1. Think Before Coding

**Don't assume. Don't hide confusion. Surface tradeoffs.**

Before implementing:
- State your assumptions explicitly. If uncertain, ask.
- If multiple interpretations exist, present them - don't pick silently.
- If a simpler approach exists, say so. Push back when warranted.
- If something is unclear, stop. Name what's confusing. Ask.

## 2. Simplicity First

**Minimum code that solves the problem. Nothing speculative.**

- No features beyond what was asked.
- No abstractions for single-use code.
- No "flexibility" or "configurability" that wasn't requested.
- No error handling for impossible scenarios.
- If you write 200 lines and it could be 50, rewrite it.

Ask yourself: "Would a senior engineer say this is overcomplicated?" If yes, simplify.

## 3. Surgical Changes

**Touch only what you must. Clean up only your own mess.**

When editing existing code:
- Don't "improve" adjacent code, comments, or formatting.
- Don't refactor things that aren't broken.
- Match existing style, even if you'd do it differently.
- If you notice unrelated dead code, mention it - don't delete it.

When your changes create orphans:
- Remove imports/variables/functions that YOUR changes made unused.
- Don't remove pre-existing dead code unless asked.

The test: Every changed line should trace directly to the user's request.

## 4. Goal-Driven Execution

**Define success criteria. Loop until verified.**

Transform tasks into verifiable goals:
- "Add validation" → "Write tests for invalid inputs, then make them pass"
- "Fix the bug" → "Write a test that reproduces it, then make it pass"
- "Refactor X" → "Ensure tests pass before and after"

For multi-step tasks, state a brief plan:
```
1. [Step] → verify: [check]
2. [Step] → verify: [check]
3. [Step] → verify: [check]
```

Strong success criteria let you loop independently. Weak criteria ("make it work") require constant clarification.

---

**These guidelines are working if:** fewer unnecessary changes in diffs, fewer rewrites due to overcomplication, and clarifying questions come before implementation rather than after mistakes.

## RLC continuation

Before new work, read `.engineering/STATE.md`, `.engineering/TASKS.md`, `docs/ARCHITECTURE.md`, and the relevant code. Use `tools/validate.py` and existing CI rather than creating a second verification harness. Keep production readiness claims tied to executed evidence. Do not push, publish or release without explicit authorization.

When the user says `resume`, including in a new session, recover the project context from `.engineering/STATE.md`, `.engineering/TASKS.md`, and the relevant engineering records, including handoff notes, blockers, decisions, and verification evidence. Run `python3 scripts/engineering/tasks.py next` to select the highest-priority eligible task.

Autonomously implement, test, review, and verify the task against its acceptance criteria. Record progress, verification results, and blockers in the relevant engineering records, then select the next highest-priority unblocked task. Continue until all actionable tasks are complete or execution limits are reached. Do not request routine human input. Preserve all existing engineering rules and permission boundaries, and continue with other unblocked work when a task requires human input or authorization.

Current and future testing agents may recursively discover and open supported media in `/home/raman/system-design/` as an additional real-world test source. Treat the directory and its contents as read-only. Do not modify, delete, move, or upload them. Keep test output and any temporary files in the repository's ignored `target/` directory. Record measured results in `.engineering/VERIFICATION.md`.

### Development scope and blocker recovery

All current and future agents follow this scope. Continue independent, permitted work in this order: Liquid Glass UI, playback functionality, accessibility, functional testing, performance optimization, packaging and documentation. ENG-005 and other deferred security-specific tasks require separate review before continuation. Preserve existing implementations, unfinished changes and unresolved requirements.

1. If a platform safety restriction prevents an operation, stop the affected task.
2. Run `python3 scripts/engineering/tasks.py block-policy TASK-ID --restriction '…' --unresolved '…'`. Record the specific restriction and outstanding acceptance requirements in `.engineering/TASKS.md`. Preserve prior evidence.
3. Do not retry, rephrase, delegate or seek another route to the restricted operation. Leave the task `BLOCKED_POLICY` unless the restriction is resolved by the platform.
4. Use `DEFERRED` for work intentionally set aside, and record what requires separate review and what remains open. Keep ordinary technical and external blockers distinct from safety restrictions.
5. Run the queue selector again and continue implementation, testing and verification of the next eligible task. Work that depends on a blocked or deferred task stays pending until its dependencies are complete.

Preserve security controls and verification requirements. Mark a task `DONE` only after its acceptance criteria are verified.

## RLC GUI design

Read and apply the project-local [rlc-liquid-glass skill](.agents/skills/rlc-liquid-glass/SKILL.md) before making any GUI change. Use the shared design tokens and components, follow the accessibility and rendering requirements, and verify changed interfaces in the running application. Record visual and performance evidence in `.engineering/VERIFICATION.md` when applicable.
