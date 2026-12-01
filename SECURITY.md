# Security policy

RLC has no production-supported release series yet. Workspace version `0.1.0`
is a development version, not a declaration of a supported release. Fixes target
`main`; no backport window, response SLA or security support for old commits is
promised. The [readiness audit](docs/PRODUCTION_READINESS.md) remains NO-GO for
production. Native media parsing is not isolated in an OS process sandbox;
cooperative limits do not make hostile media safe.

## Report a vulnerability privately

Do not open a public issue, discussion or PR containing exploit details, sensitive
media, crash dumps or credentials. When enabled, use GitHub's **Report a vulnerability**
button on the repository's [Security page](https://github.com/raman118/rlc/security)
to reach the maintainer privately. Private vulnerability reporting was **disabled**
on 2026-12-01; enabling it and verifying the report path are required setup tasks.
No project security email is currently published. If the private route is still
unavailable, open only a generic public request for a confidential contact, with
no vulnerability details, and wait for an agreed private channel. This is an
explicit reporting gap, not a functioning private inbox. For compromised GitHub
accounts or abuse of GitHub itself, use GitHub's support/reporting facilities.

Once a private channel is established, include affected commit/version, OS and
architecture, native library versions, build flags, impact, and minimal steps.
Share only media you are entitled to share. Prefer a small generated fixture;
agree on a private transfer route before sending any exploit or large file.
Maintainers and reporters should coordinate a disclosure date, fix, regression
coverage and advisory. An unconfirmed report is not automatically assigned a CVE.
Give credit only with the reporter's consent. No bug bounty is offered.

## Maintainer handling

Acknowledge when available, assess exposure and affected dependencies privately,
restrict access to the report, and agree on next steps with the reporter. Use a
private GitHub security advisory for coordination when available. Test the fix
without publishing the exploit prematurely. Publish an advisory and release only
after owner authorization, using the existing release process. Record affected
versions and recovery steps. If a report cannot be handled promptly, tell the
reporter; do not silently impose an indefinite embargo.

Dependency alerts and maintenance warnings are review work, not automatic
vulnerabilities. The strict dependency CI gate deliberately fails on unmaintained
packages; see the audit for known findings. Do not suppress alerts without a
reviewed, documented justification. Native source pins, signatures and complete
redistribution notices require separate review in [DISTRIBUTION.md](docs/DISTRIBUTION.md).

Setup reference: [GitHub private vulnerability reporting](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository).
