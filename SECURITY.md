# Security Policy

Thank you for helping keep EpycSolutions Group projects and their users safe.

Security vulnerabilities must **never** be disclosed publicly. Do not open a
public issue, pull request, discussion or comment about a suspected
vulnerability.

---

## Reporting a vulnerability

Report suspected vulnerabilities **privately**, using one of the following
channels:

1. **Email (preferred):** send the report to
   [support@epycsolutions-group.eu](mailto:support@epycsolutions-group.eu) with
   the subject line **`[SECURITY]`**.
2. **GitHub Private Vulnerability Reporting:** open the repository's
   **Security** tab, choose **Report a vulnerability**, and describe the issue,
   the affected component and the potential impact.

> [!IMPORTANT]
> Security vulnerabilities MUST **not** be reported publicly - neither through
> GitHub issues or pull requests, nor through Discord or any other public
> channel. Use only the private channels listed above.

### What to include

- A clear description of the vulnerability and its impact.
- Affected versions, components or endpoints.
- Reproduction steps or a proof of concept.
- Any known mitigating factors or workarounds.
- Your contact information for follow-up (optional, but helpful).

### What not to include

- Exploit code against third-party systems you do not own.
- Personal data of other people.
- Public proof-of-concept links before a fix is released.

## Responsible disclosure

We follow coordinated responsible disclosure:

1. Report the vulnerability privately.
2. Allow the maintainers reasonable time to investigate and remediate before any
   public disclosure.
3. Do not exploit the vulnerability beyond what is necessary to demonstrate it.
4. Do not access, modify or delete data that does not belong to you.
5. Coordinate the timing and content of any public disclosure with the
   maintainers.

We will credit reporters in the release notes if they wish and if it does not
put them at risk.

## Handling of sensitive information

- Sensitive security information remains private until a fix is released.
- Access to a report is limited to the maintainers and those who need it.
- Reports are never stored in public repositories, issues or logs.
- Personal data in a report is minimized and protected.

## Supported versions

Only versions that are currently supported receive security updates.

EUTERPE has not had a public release yet; the current development version is
`0.1.0`. Until the first release is published, no released version is supported
and only the current development line receives security fixes. The supported
version table below MUST be updated with the first public release.

| Version | Supported          |
| ------- | ------------------ |
| `0.1.x` | :white_check_mark: (development line, no public release yet) |

Do not invent supported versions. Update this table when a release is tagged (see
[`docs/operations/release-and-lifecycle.md`](docs/operations/release-and-lifecycle.md)).

## Security report process

1. **Acknowledgment.** The maintainers acknowledge receipt within a reasonable
   time.
2. **Assessment.** The report is triaged for severity and validity.
3. **Remediation.** A fix is developed, tested and reviewed privately.
4. **Release.** The fix is released following the release process.
5. **Disclosure.** A coordinated public disclosure is published after the fix,
   including a description and credit where appropriate.

## Expected response steps

- Confirm the report and set expectations with the reporter.
- Keep the reporter informed of material progress.
- Prioritize according to severity, following the product governance rules.
- Provide a fix and, where necessary, a mitigation or workaround.

## Security updates

- Security fixes are released as a priority and documented in `CHANGELOG.md`
  without revealing exploitable details before the fix is available.
- Critical fixes may be released outside the regular cycle.
- Updates are distributed through the project's documented update channel.
- Do not deploy security fixes to production without following the project's
  change and release process.

## Scope

This policy applies to all EpycSolutions Group repositories. A project may define a
project-specific `SECURITY.md` with additional details, provided it does not
weaken this policy.
