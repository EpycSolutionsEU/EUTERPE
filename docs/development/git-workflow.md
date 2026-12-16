# Git Workflow

> **Status:** Binding
> **Scope:** All EpycSolutions Group repositories
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

The Git workflow is uniform across all EpycSolutions Group projects. This document
defines branches, naming, commits, pull requests, reviews, merges, versions and
changelogs.

## 2. Permanent branches

| Branch | Role |
| --- | --- |
| `dev` | Primary development branch and the **default** branch. |
| `release` | Stable release branch. Contains only approved states. |

Additional temporary working branches exist as defined in section 3.

## 3. Temporary branch naming

| Prefix | Purpose |
| --- | --- |
| `feature/<feature-name>` | New functionality |
| `fix/<fix-name>` | Bug fixes |
| `hotfix/<hotfix-name>` | Urgent fixes for released states |
| `refactor/<refactor-name>` | Behavior-preserving restructuring |
| `docs/<documentation-name>` | Documentation only |
| `test/<test-name>` | Tests only |
| `chore/<task-name>` | Maintenance, build, tooling |

Names MUST use lower case and hyphens (for example `feature/user-authentication`).

## 4. Binding branch rules

- `dev` MUST always be the default branch.
- New development work MUST start from `dev`.
- New features MUST be developed on separate feature branches.
- Different developers MAY work independently on different feature branches.
- Completed features MUST be merged into `dev` via pull request.
- A merge into `release` is possible only when it is explicitly intended and
  approved as a release target.
- `release` MUST contain only approved development states.
- Direct commits to `release` are prohibited.
- Direct commits to `dev` SHOULD be avoided.
- Pull requests MUST be reviewable.
- Merge conflicts MUST be resolved in a controlled way.
- Force pushes to `dev` and `release` are prohibited.
- Feature branches MUST be deleted after a successful merge.
- The Git history MUST remain traceable.

## 5. Commit conventions

Commits MUST follow
[Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<optional scope>): <description>

<optional body>

<optional footer>
```

Allowed types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`,
`build`, `ci`, `chore`, `revert`.

- The description MUST be in the imperative mood.
- Breaking changes MUST be marked with `!` after the type or scope and MUST
  include a `BREAKING CHANGE:` footer.
- One logical change per commit.

## 6. Pull request process

- Open the pull request against `dev`; against `release` only for approved
  release merges.
- Complete the [pull request template](../../.github/PULL_REQUEST_TEMPLATE.md).
- Link the related issue(s).
- Keep the change focused.
- Ensure CI passes.
- Request the required reviewers.

## 7. Code reviews

- At least one review is required before merge.
- Release merges require the reviewers defined by the release process.
- Reviewers MUST check correctness, security, privacy, accessibility, tests,
  documentation and maintainability.
- Findings MUST be resolved before merge.
- Substantial changes after an approval require a new review.

## 8. Merge strategy

- `feature/*`, `fix/*`, `refactor/*`, `docs/*`, `test/*`, `chore/*` into `dev`:
  **squash merge** SHOULD be used to keep `dev` history clean, unless the commit
  history is meaningful and should be preserved.
- `dev` into `release`: **merge commit** (or a reviewed release merge) SHOULD be
  used so that release boundaries remain traceable.
- Rebasing a shared branch that others depend on MUST NOT be done.
- The merge method MUST preserve a traceable history.

## 9. Branch protection

Some branch protection rules can only be configured in GitHub and cannot be
enforced by repository files alone. The required settings are documented in
[Branch Protection](../operations/branch-protection.md). The following MUST be
enforced:

- No force pushes to `dev` and `release`.
- No direct pushes to `release`.
- Required status checks (CI) before merge.
- At least one approving review before merge.

## 10. Release tags and versioning

- Releases MUST be tagged using Semantic Versioning (`vMAJOR.MINOR.PATCH`).
- Tags MUST point to the released state on `release`.
- Versioning MUST follow
  [Release and Lifecycle](../operations/release-and-lifecycle.md).

## 11. Changelog

- Every notable change MUST be recorded in `CHANGELOG.md`.
- The changelog MUST reflect the actual development state and MUST NOT invent
  releases.
- The format follows [CHANGELOG.md](../../CHANGELOG.md).
