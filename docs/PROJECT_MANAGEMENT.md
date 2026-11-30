# Project management and triage

The [roadmap](../ROADMAP.md) states priorities. `.github/milestones.json` defines
three proposed milestones without invented due dates or issue numbers. They are
not live until an authorized maintainer applies the metadata plan. Feature
proposals become implementation work only after a maintainer accepts scope and
validation criteria. Do not promise ownership or delivery on another person's behalf.

## Issue lifecycle

New reports start with `status: needs-triage`. A maintainer checks for sensitive
security content, duplicates, current behavior and enough reproduction details.
Route vulnerabilities privately under SECURITY.md rather than collecting exploit
information in the public issue. Link a canonical issue when closing a duplicate;
explain a declined or invalid report rather than closing without context.

For an actionable issue, keep one primary type (`bug`, `enhancement`,
`documentation` or `question`), one status, relevant area/platform labels and a
priority when scheduling. Bug reports can have a severity separately. Replace
status labels as the issue moves to `status: accepted`, `status: needs-info` or
`status: blocked`. State exactly what information or dependency is missing. Link
a fixing PR and close only when its acceptance criteria are satisfied. Reopen a
regression with new evidence. The bot does not assign priorities, make security
judgments, close old reports, comment, or repeatedly relabel accepted issues.

| Severity | Meaning |
| --- | --- |
| critical | Security exposure, data loss or broad compromise; sensitive evidence stays private. |
| major | Crash, hang or failure of core playback/installation. |
| normal | Wrong behavior with a practical workaround. |
| minor | Limited visual, wording or convenience defect. |

| Priority | Scheduling meaning |
| --- | --- |
| p0 | Immediate containment or a release-stopping incident. |
| p1 | High-impact work needed before production release. |
| p2 | Normal planned work. |
| p3 | Useful follow-up without a delivery commitment. |

Severity measures impact; priority reflects impact, exposure, scope and available
maintainer capacity. Reporters' self-assessments are input, not automated
classification. All exact label names/colors/descriptions live in
`.github/labels.json`. Unmanaged existing labels are preserved by the sync tool.
A milestone groups acceptance work; it is not a promise that all tasks ship in a
particular version. Do not add deadlines unless maintainers explicitly agree.

## Feature planning

A proposal should state the user problem, scope/non-goals, alternatives, affected
crates, dependency/license implications and measurable acceptance evidence.
Include native/device/platform requirements and risks to concurrency, A/V sync,
FFI, resource bounds and existing media behavior. Larger changes should use small
reviewable PRs and record a design decision in the relevant architecture section.
Avoid a second task list that silently diverges from the readiness audit.

Suggested project-board fields are Status, Type, Priority, Area, Platform and
Milestone, with views for Triage, Release gates, Platform validation and Newcomers.
A GitHub Project has not been created. Board automation and imports require a
separate authorized setup; labels/milestones work without a board.

## Good first issues

Apply `good first issue` only when a maintainer provides:

- A bounded, agreed outcome and an existing-code pointer.
- Reproduction/setup commands and a fixture the contributor may legally use.
- Acceptance criteria and the checks needed to verify them.
- A named willing review contact, prerequisites and a way to ask questions.
- A reasonable scope that avoids security-critical FFI, concurrency redesign,
  private media, special hardware or undocumented platform access.

Possible candidates are a missing rustdoc example for a shared time contract,
a user-guide clarification reproduced against current behavior, or a small
fixture-based parser regression already understood by a maintainer. These are
candidate shapes, not published tasks or preassigned work. The reporter should
not have to solve an unresolved resource-isolation or native-crash investigation
to complete a supposedly beginner-friendly issue. Review the label when scope
changes; remove it if the task no longer meets these requirements.

## Maintainer cadence

Review new reports and dependency PRs as availability permits, revisit blocked
work before releases, and keep owners/acceptance criteria current. Do not run a
stale bot that closes valid unresolved bugs merely for inactivity. Release
milestones close only after their evidence is reviewed; remaining work should
be explicitly rescheduled. [Governance](../GOVERNANCE.md) defines decision authority.
