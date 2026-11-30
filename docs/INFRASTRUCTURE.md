# Open-source infrastructure and verification

The initial inspection found mature engineering evidence and distribution
workflows, but no contribution/conduct/security/governance files or GitHub forms.
This change reuses the existing Rust, dependency and distribution workflows;
there is no replacement CI/release pipeline or second architecture specification.
[REPOSITORY_SETTINGS.md](REPOSITORY_SETTINGS.md) records the read-only remote
inspection and exact manual activation steps.

## Sources of truth

| Concern | Source |
| --- | --- |
| Contribution, conduct, security, governance, maintainer roles | Root policy files linked from README |
| User/developer/API usage | docs/USER_GUIDE.md, DEVELOPMENT.md, API.md |
| Current architecture and measured limitations | ARCHITECTURE.md and dated audit/distribution evidence |
| Scope and planning | ROADMAP.md, PROJECT_MANAGEMENT.md, .github/milestones.json |
| Labels, ownership and recommended protection | .github/labels.json, CODEOWNERS, branch-protection.json |
| Dependency proposals | .github/dependabot.yml; native/archive pins still need manual review |
| Local configuration validation | tools/check_infrastructure.py and tools/tests/ |

The historical phase plan no longer contains active push permission. README and
architecture statements distinguish current implementation from initial design
intent. Version `0.1.0` remains unreleased; no release dates, new maintainers,
existing support channels or platform certifications are invented.

## Automation

| Workflow | Purpose and authority |
| --- | --- |
| Rust | Existing fmt/Clippy/tests/stress, strict dependency gate; adds warning-denied rustdoc and API artifact. Read token. |
| Infrastructure | Every push/PR/manual run: local links/forms/policy/actionlint, infrastructure regression tests and packaging regressions. Read token, no path-filtered required checks. |
| Issue triage | Open/reopen issues: add needs-triage only when no status exists. Issues-write token, no checkout/comments or auto-close. |
| Repository metadata | Manual read-only preview; explicit apply behind a protected environment. No issue creation or unrelated metadata deletion. |
| Distribution artifacts / Flatpak artifact | Existing platform build/package/install/probe definitions; no support claim until executed. |
| Publish reviewed release | Existing explicit manual authorization and protected environment; no publication was performed here. |

All action references are commit-pinned. The existing MSYS2 action is now pinned,
and Windows' native installer tests select Python 3.12 rather than an unknown
runner default. The existing cargo-audit policy remains strict; infrastructure
work does not resolve its unmaintained dependency findings. A failing dependency
gate must not be presented as fully green CI.

## Local validation

Run the commands in [DEVELOPMENT.md](DEVELOPMENT.md#documentation-and-infrastructure-checks).
The infrastructure checker produces `target/infrastructure/checks.json`; tests
exercise duplicate YAML keys/1.2 boolean handling, local links/anchors, form
label/ID consistency, unsafe workflow patterns, metadata preview/idempotence, and the actual issue-triage
JavaScript against four mocked API scenarios. Node is required in CI; this single
local JavaScript test is explicitly skipped if Node is absent.
Actionlint is locked by platform/archive hash and extracted only to `target/`.
The metadata preview reads GitHub through gh; it does not apply changes by default.

The checker is intentionally a local consistency gate, not a claim to implement
GitHub's entire server-side schema. It checks repository Markdown file targets
and ordinary heading anchors, not external URL availability, arbitrary HTML,
every Markdown extension, author identities or live permissions. Generated
`target/` links are excluded. Actionlint's ShellCheck integration is disabled;
workflow/action behavior and PowerShell/Swift/native packaging still need their
actual platforms. New configuration validation tests use mocked APIs, not live
remote writes.

Local checks passed for seven workflows, 29 Markdown files, 11 infrastructure
regressions (including four mocked JavaScript scenarios) and 12 packaging tests.
Formatting, Clippy and Rust tests passed with/without VAAPI, and warning-denied
rustdoc passed. The strict cached-database audit still fails on two unmaintained
dependencies; no advisory is ignored.

Final command results and remaining execution gaps are recorded in
[the verification record](development/infrastructure-2026-12-01.json).
The Rust harness and rustdoc run against local development libraries; no desktop
behavior changes are introduced by this task. No remote workflow is dispatched,
no labels/milestones/settings are applied and no release is published. The
public-production NO-GO verdict remains unchanged.
