# Contributing to EpycSolutions Group projects

Thank you for contributing. This guide describes the mandatory process for all
EpycSolutions Group repositories. It applies to internal developers and external
contributors alike.

By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

---

## 1. Prerequisites for participation

- A GitHub account with access to the repository.
- Git installed and configured with a stable identity (`user.name`, `user.email`).
- Read and accepted the [Code of Conduct](CODE_OF_CONDUCT.md).
- Read this document, the [Engineering Constitution](docs/standards/engineering-constitution.md)
  and the [Git workflow](docs/development/git-workflow.md).
- Never include secrets, credentials or personal data in commits, issues or
  pull requests.

## 2. Repository structure

Understanding the layout is required before opening a pull request:

```text
.github/            GitHub configuration (issues, PRs, workflows, labels)
docs/               Engineering and project documentation
docs/standards/     Binding standards
docs/architecture/  Architecture documentation and ADRs
docs/development/   Development, Git and dependency guidance
docs/operations/    CI/CD, DevOps and release documentation
docs/security/      Security, privacy and AI standards
```

Source code locations are project specific and documented in the project's
`README.md`.

## 3. Development environment

1. Fork or clone the repository.
2. Set up the required runtime for the project (see the project `README.md`).
3. Ensure `.editorconfig` support in your editor.
4. Run the project's build, lint and test commands before committing.

Do not commit local environment files (`.env` and similar). Use the provided
`.env.example` if present.

## 4. Branch conventions

The permanent branches are `dev` (primary, default) and `release` (stable
releases). All work happens on temporary branches created from `dev`:

| Prefix       | Purpose                          |
| ------------ | -------------------------------- |
| `feature/`   | New functionality                |
| `fix/`       | Bug fixes                        |
| `hotfix/`    | Urgent fixes for released states |
| `refactor/`  | Behavior-preserving restructuring |
| `docs/`      | Documentation only              |
| `test/`      | Tests only                      |
| `chore/`     | Maintenance, build, tooling     |

Example: `feature/user-authentication`.

Rules:

- Start work from an up-to-date `dev`.
- Do not commit directly to `release`.
- Avoid direct commits to `dev`.
- Force pushes to `dev` and `release` are forbidden.
- Delete the branch after a successful merge.

## 5. Commit conventions

Commits follow [Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<optional scope>): <description>

<optional body>

<optional footer>
```

Allowed types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`,
`build`, `ci`, `chore`, `revert`.

Examples:

```text
feat(auth): add refresh token rotation
fix(api): reject empty pagination cursor
docs(security): document responsible disclosure
```

Rules:

- One logical change per commit.
- Write the description in the imperative mood.
- Reference issues in the footer (`Refs #123`, `Closes #123`).
- Breaking changes must be marked with `!` and a `BREAKING CHANGE:` footer.

## 6. Creating an issue

Use the provided issue forms:

- **Bug Report** for defects.
- **Feature Request** for new capabilities.
- **Task** for concrete engineering work.
- **Improvement** for optimizations and refactorings.
- **Documentation** for documentation issues.

Security vulnerabilities must **not** be reported as public issues. See
[SECURITY.md](SECURITY.md).

For general questions about contributing and project communication, use the
official [EpycSolutions Group Discord](https://discord.gg/fRQTnHYrek). For
individual technical problems, use the support channel instead of an issue:
[support@epycsolutions-group.eu](mailto:support@epycsolutions-group.eu) (see
[SUPPORT.md](SUPPORT.md)).

## 7. Feature development

1. Create an issue describing the work.
2. Create a branch from `dev` using the correct prefix.
3. Implement the change in focused commits.
4. Add or update tests.
5. Update documentation and `CHANGELOG.md` when behavior changes.
6. Push the branch and open a pull request against `dev`.

## 8. Pull requests

- Open the pull request against `dev`, except for approved release merges.
- Complete the [pull request template](.github/PULL_REQUEST_TEMPLATE.md).
- Link the related issue(s).
- Mark the change type and the security and privacy relevance.
- Keep the pull request focused and reviewable.
- Ensure all CI checks pass before requesting review.
- Resolve review conversations before merging.

## 9. Code reviews

- Every change requires at least one review before merge. Release merges require
  the reviewers defined by the release process.
- Reviewers check correctness, security, privacy, tests, documentation and
  maintainability.
- Author and reviewer address findings before merge.
- Approvals are not transferable; a new review is required after substantial
  changes.

## 10. Testing

- Add tests for new behavior and for bug fixes.
- Follow the [Testing and Quality Assurance standard](docs/standards/testing-and-quality-assurance.md).
- Choose the appropriate test level (unit, integration, end-to-end, API,
  security, regression, performance) based on the project type.
- Never merge with failing tests. Do not disable or skip tests without a
  documented reason and a tracking issue.

## 11. Documentation obligations

- User-facing behavior changes require a `README.md` update.
- Architectural or operational changes require updates under `docs/`.
- Every notable change requires a `CHANGELOG.md` entry.
- Documentation must reflect the actual implementation state.

## 12. Quality requirements

- Follow the [Engineering Constitution](docs/standards/engineering-constitution.md).
- Code must be readable, tested and maintainable.
- No secrets, no hard coded credentials, no sensitive data in logs or tests.
- No unrelated changes in a pull request.
- Respect the repository's license.

## 13. Handling breaking changes

- Avoid breaking changes whenever a non-breaking alternative exists.
- When unavoidable, document the change, the reason and the migration path.
- Mark the change with `BREAKING CHANGE:` and the `breaking-change` label.
- Follow the deprecation and lifecycle rules in
  [Release and Lifecycle](docs/operations/release-and-lifecycle.md).

## 14. Getting help

- For general questions about contributing and project communication, use the
  official [EpycSolutions Group Discord](https://discord.gg/fRQTnHYrek).
- For individual technical problems and requests, contact the support channel:
  [support@epycsolutions-group.eu](mailto:support@epycsolutions-group.eu) (see
  [SUPPORT.md](SUPPORT.md)).
- The maintainers are listed in [CONTRIBUTORS.md](CONTRIBUTORS.md).
- Security vulnerabilities must never be reported publicly. See
  [SECURITY.md](SECURITY.md).
