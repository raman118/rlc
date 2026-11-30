# GitHub repository configuration

Local files cannot enable all GitHub features. The current changes have not been
pushed and no settings, labels, milestones, environments, issues or announcements
have been created remotely. Perform the following only with owner authorization.
These steps target `raman118/rlc`; forks must adapt ownership and reporting routes.

## Read-only inspection: 2026-12-01

Authenticated GitHub REST reads showed:

| Setting | Observed state |
| --- | --- |
| Repository/default branch | Public `raman118/rlc`; `main` |
| Issues / wiki | Enabled / enabled |
| Discussions | Disabled |
| Private vulnerability reporting | Disabled |
| Branch protection for main | API reported `Branch not protected` (404) |
| Rulesets | No repository rulesets returned |
| Labels | Ten GitHub default labels, including accessibility |
| Milestones | None returned |
| Environments | None returned |
| Releases | None returned |
| Actions | Enabled; allowed actions set to all |
| Workflow token | Default read access; workflow PR approval disabled |
| Community profile | 42%; no contribution, conduct or issue/PR templates on remote main |

These are dated observations, not continuous monitoring. The live repository
will differ after setup. Token capabilities, billing/plan restrictions, secret
values and every organization/account policy were not audited. Do not infer a
private reporting inbox, reviewers or a release from local files alone.

## Activation order

1. Review and merge these files through the authorized contribution process.
   CODEOWNERS and templates take effect from the relevant GitHub branch; metadata
   automation and community files need to be available on the default branch.
2. Enable **private vulnerability reporting** in Settings > Security/Advanced
   Security as presented by GitHub. Verify the reporter-facing path and update
   SECURITY.md's status. Publish a real confidential conduct contact and alternate
   reviewer, with consent, before advertising a staffed moderation service.
3. Review the metadata preview and apply labels/milestones only after authorization.
   Templates/bot/Dependabot refer to these names; apply them before inviting reports.
4. Run the checks on GitHub and confirm their exact reported contexts before
   enabling the branch policy. The strict dependency gate is currently known to
   fail; retaining it as required intentionally blocks merges until resolved.
5. Configure protected environments **before** dispatching either write-capable
   workflow. Then configure Discussions, categories, notifications and moderation.
6. Review the remaining checklist and record the live settings/date in a follow-up.
   Do not claim native platform/release gates are passed by activating these features.

## Labels and milestones

`.github/labels.json` and `.github/milestones.json` are the source of truth for
managed metadata. Preview against the current remote with authenticated `gh`:

```sh
python3 tools/github_metadata.py --repo raman118/rlc
# Only after owner authorization and review of that plan:
python3 tools/github_metadata.py --repo raman118/rlc --apply
```

Preview performs GETs only. Apply creates missing entries and updates managed
colors/descriptions, preserving unrelated labels, closed milestone state and due
dates. It never deletes labels/milestones, assigns issues, posts comments or
creates issues. It is designed to be idempotent. The manual `Repository metadata`
workflow offers the same preview and an explicit `apply` input (default false);
its write job is gated by `repository-administration` and uses the exact source
commit inspected by the preview job. Preview its plan before approving that
environment. The live metadata is read again before applying scoped updates. Milestones are acceptance groups with no promised dates.

## Main branch protection

`.github/branch-protection.json` is a reviewed **recommendation**, not an applied
rule. It requires PRs, current status checks, resolved conversations and linear
history, blocks force pushes/deletions, and applies protections to administrators.
Required contexts are the unconditional PR jobs `check`, `dependencies` and
`Infrastructure checks`. The Rust check includes warning-denied API docs.
Tag/path-only platform builds are not required on every PR; their verified runs
remain release gates. The checks are intentionally not renamed by this change.

The template requires zero approvals and does not require code-owner approval
because the owner is the only appointed maintainer and cannot approve their own
PR. This still requires a PR and passing checks; it is not independent review.
After a second willing maintainer has write access, raise approving reviews to
at least one, require code-owner review and consider last-push approval. Keep
stale approval dismissal. Do not configure impossible self-approval requirements
and then bypass them silently. Explain any emergency exception in the resulting PR.

After authorization, an administrator can apply the recommendation with GitHub's
UI or the branch-protection REST API, using this file as the request body. Inspect
existing protection first; an API PUT replaces the listed policy, so reconcile
custom rules before applying. A ruleset is an alternative; do not create
conflicting duplicate policies. Confirm CODEOWNERS parsing and owner write access.
Keep signed-commit requirements optional until contributors have a documented,
accessible signing path; do not mistake a signature for code review.

References: [protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches),
[code ownership](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners).

## Workflows, tokens and environments

Keep Actions' default token read-only, workflow PR approvals disabled, and fork
workflow approval enabled for contributors who are not trusted. All referenced
actions are pinned to immutable commit SHAs. Dependabot proposes updates; it does
not auto-approve or auto-merge them. Review native build pins and actionlint's
archive lock manually; Dependabot does not update arbitrary JSON source locks.

Only Issue triage and authorized metadata application need `issues: write`.
Only authorized release publication needs `contents: write`. Issue triage has
no checkout and consumes issue identifiers as data. Do not add privileged PR
execution, secrets or untrusted branch checkouts to that workflow. Builds of
untrusted PRs have no signing credentials. Review workflow changes as code.
See [GitHub Actions security guidance](https://docs.github.com/en/actions/reference/security/secure-use).

Create `release` and `repository-administration` environments. Restrict deployment
branches/tags appropriately, require owner approval and disable administrator
bypass where supported. With a single owner, allowing that owner to approve their
own manual request is an explicit capacity limitation, not a second independent
review. Tighten self-review rules when another trusted reviewer is appointed.
The environments are currently absent: merely referencing one in YAML can create
an unprotected environment, so the file reference is **not** a protection guarantee.
Do not dispatch the write jobs until these protections are configured.

Use read-only secrets/credentials where possible. Configure signing only on
trusted authorized builders, never fork jobs. Follow DISTRIBUTION.md for actual
release/signing gates; no credentials are added here. Tag build workflows do not
publish. `Publish reviewed release` is manual, requires `PUBLISH`, validates
artifact provenance/checksums and should run only after owner release authorization.

## Community, notifications and project settings

- Enable Discussions only after moderation/reporting routes are usable; follow
  [the category plan](COMMUNITY.md#discussions-activation-plan). Match slugs to form
  filenames, restrict Announcements posting, and review community guidelines.
- Enable Dependabot alerts/security updates and the dependency graph where
  available. Review version-update PRs configured by dependabot.yml. Keep the
  existing strict cargo-audit/cargo-deny CI gate; known warnings are not waived.
- Consider GitHub secret scanning/push protection where supported. GitHub's native
  scanners do not cover every native dependency or all media-parser flaws.
- Configure repository description/topics honestly (Rust, media player, Linux,
  LGPL), homepage to actual docs only, and squash merging with branch cleanup.
  Do not enable auto-merge or a merge queue without testing the required checks.
- Use docs/ as the documentation source. Inspect any existing wiki content before
  disabling the wiki to avoid silently hiding useful material. No wiki was edited.
- A GitHub Project is optional; suggested fields/views are in PROJECT_MANAGEMENT.md.
  No board or milestone due dates have been invented. Subscribe to triage/security
  notifications only with the relevant maintainers' consent.
- Protect release tags from unauthorized movement/deletion after defining the
  release role. Record who can publish and how access is revoked. Do not create
  tags/releases or registry submissions as a side effect of repository setup.

Before announcing community readiness, verify forms as a contributor, an external
fork PR with limited token permissions, code-owner review requests, required-check
names, private reporting access and a preview-only metadata workflow run. Remote
execution and UI validation require authorized follow-up; local syntax checks do
not establish that these settings have taken effect.
