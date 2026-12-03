# Contributing to RLC

RLC welcomes fixes, documentation, tests and careful platform validation. It is
an early Rust media player with a Linux execution baseline; Windows/macOS runtime
support and production safety remain open work. Read the [code of conduct](CODE_OF_CONDUCT.md)
and [roadmap](docs/ROADMAP.md). Report vulnerabilities through [SECURITY.md](SECURITY.md),
not a public issue or a reproducer attached to a pull request.

## Getting started

Follow the [developer guide](docs/DEVELOPMENT.md) to install native dependencies,
build, and run checks. The [architecture](docs/ARCHITECTURE.md) explains crate
boundaries; [API guide](docs/API.md) explains the actual public interfaces.
[Good first issue guidelines](docs/PROJECT_MANAGEMENT.md#good-first-issues) explain
how to choose a bounded task. Ask for clarification on the issue before beginning
an ambiguous feature; a draft PR is useful for work already underway.

Use a branch in your fork, make focused commits and open a pull request against
`main`. Describe the problem, resulting behavior, tests actually executed and
anything unverified. Link an existing issue when relevant; a small correction
does not need a separate issue. Large API, concurrency, dependency, platform or
behavior changes need a design discussion and acceptance criteria first. Existing
review requests and release gates still apply to maintainer-authored changes.

## Checks and review

For Rust changes, run the validation harness described in the developer guide.
For docs and GitHub configuration, run the infrastructure checks. Exercise
regressions affected by your change; native device, display and long-running
checks are explicit opt-ins. Do not describe a compile check as playback testing.
Include environment, exact commands, exit status and the scope of any result.
Generated fixtures/logs stay under ignored `target/`; do not commit private media,
large binaries, crash dumps, credentials or personal paths from user reports.

Follow the [coding standards](docs/CODING_STANDARDS.md). Review may request tests,
clearer errors, documentation or a smaller change. Address comments in commits;
maintainers may squash on merge. There is no required commit-message convention
or mandatory sign-off trailer. A useful subject states the concrete change.
Maintainer availability is voluntary; no review or response SLA is promised.

A contribution is complete when its implementation, tests and documentation agree.
Maintainers record significant user-facing changes under Unreleased in
[CHANGELOG.md](CHANGELOG.md). Do not regenerate historical benchmark/audit evidence
to make a failed result appear green. Report known dependency failures explicitly;
do not waive security or maintenance notices merely to obtain a passing check.

## Licensing and provenance

RLC's original code is LGPL-2.1-or-later. Contributions to those files use that
license; preserve notices and separately licensed third-party material. No CLA
or copyright transfer is required. Include the source, license, version and
redistribution requirements for new dependencies or assets before adding them.
Read VLC only to understand architecture: do not copy or mechanically translate
its implementation. The VLC checkout surrounding this repository is read-only;
keep all RLC edits and generated files inside `rlc/`.

## Decisions and maintenance

See [governance](docs/GOVERNANCE.md), [maintainers](docs/MAINTAINERS.md),
[project management](docs/PROJECT_MANAGEMENT.md) and [community channels](docs/COMMUNITY.md).
Code ownership is a review routing aid, not a promise of immediate attention.
Pushing, merging, publishing and changing live repository settings require the
relevant repository authorization. Local tooling defaults to inspection or
artifact generation; it does not authorize those remote actions.
