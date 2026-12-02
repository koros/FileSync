# Security policy

FileSync is pre-release and has no supported production version. Do not place
real or sensitive files in this skeleton.

Do not publish vulnerability details, credentials or private file examples in
issues. Use the repository's **Security → Advisories → Report a vulnerability**
when private vulnerability reporting is enabled. If the button is unavailable,
do not post details publicly; ask the owner to enable private reporting without
disclosing the vulnerability.

Reports should include affected revision, a minimal synthetic reproduction,
expected/actual behavior and impact. Do not test against other people's systems
or data. No response-time or bounty commitment has been established.

Maintainers assess privately, develop a regression test and fix, and coordinate
public disclosure after mitigation. No automated report counts as security review.

Security invariants: default deny; no implicit child grants; private contextual
chunk retrieval; recheck authorization at commit; immutable revisions; no dirty
file overwrite; no mandatory telemetry or AI data egress. These are design
requirements until implemented and tested.
