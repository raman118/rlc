# Governance

RLC currently uses owner-led maintenance. The repository owner, @raman118, has
final responsibility for repository access, merge decisions and authorized
releases. No steering council, foundation, voting membership or delegated release
team currently exists. [MAINTAINERS.md](MAINTAINERS.md) records actual appointments.

Contributors propose changes in an issue or PR. Small fixes follow ordinary code
review. Changes affecting architecture, public APIs, concurrency, security,
licensing, platform promises or project direction need a written proposal stating
the problem, alternatives, risks and validation plan. Seek agreement from people
who maintain the affected code. Record the accepted decision and its rationale
in the issue/PR and update the relevant design document; do not rely on private
chat as the only record. Decisions can be revisited when evidence changes.

The maintainer resolves unresolved technical disagreements after considering
review feedback. There is no formal voting threshold or veto right assigned to
unappointed contributors. Explain a rejected proposal respectfully and preserve
its reasoning. Conduct concerns follow [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md),
not a technical majority vote. Disclose conflicts of interest and seek an
uninvolved reviewer where available.

New maintainers are nominated through a public proposal after sustained,
reliable contributions and review. The owner confirms scope and the nominee's
consent before granting the minimum necessary permissions. Update MAINTAINERS
and CODEOWNERS together. Maintainers may step back at any time; record handoff,
remove unused access and reassign review responsibility. Appointment is not
inferred from contribution count or CODEOWNERS entries alone.

The owner authorizes releases after the documented engineering, licensing,
platform and signing gates. Neither a roadmap entry nor a passing CI run is a
release authorization. License changes require rights-holder agreement where
necessary; maintenance authority alone does not permit relicensing others' code.
Governance changes themselves use a reviewed proposal and a documented owner
decision. While there is only one maintainer, succession and independent conduct
review remain limitations rather than guarantees.
