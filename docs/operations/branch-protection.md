# Branch Protection

> **Status:** Binding
> **Scope:** All EpycSolutions Group repositories hosted on GitHub
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

Branch protection cannot be fully enforced through repository files. This
document lists the **required** GitHub settings that MUST be configured for the
permanent branches `dev` and `release`.

## 2. Required settings for `release`

| Setting | Value |
| --- | --- |
| Require a pull request before merging | Enabled |
| Required approvals | At least 1 (project MAY require more) |
| Dismiss stale approvals on new commits | Enabled |
| Require review from code owners | Enabled where a `CODEOWNERS` file exists |
| Require status checks to pass | Enabled |
| Required status checks | `CI / Repository foundation` |
| Require branches to be up to date before merging | Enabled |
| Require conversation resolution | Enabled |
| Require linear history | Optional (recommended for traceable releases) |
| Allow force pushes | Disabled |
| Allow deletions | Disabled |
| Restrict who can push | Enabled; direct pushes disallowed |
| Require signed commits | Optional (recommended) |

## 3. Required settings for `dev`

| Setting | Value |
| --- | --- |
| Require a pull request before merging | Enabled |
| Required approvals | At least 1 |
| Dismiss stale approvals on new commits | Enabled |
| Require status checks to pass | Enabled |
| Required status checks | `CI / Repository foundation` |
| Require branches to be up to date before merging | Enabled |
| Require conversation resolution | Enabled |
| Allow force pushes | Disabled |
| Allow deletions | Disabled |

## 4. Status checks

The status check names are derived from the workflow and job names:

- Workflow `CI`, job `Repository foundation` → check name
  `CI / Repository foundation`.
- Additional jobs (build, lint, test) MUST be added as required checks once
  enabled and stable.

A status check MUST only be marked required when it is stable and meaningful.
Flaky checks MUST be fixed before becoming required.

## 5. Default branch

- `dev` MUST be the default branch of the repository.
- The default branch MUST be set in the repository settings.

## 6. Repository-level settings

- "Allow merge commits", "Allow squash merging" and "Allow rebase merging" MUST
  be configured to match the merge strategy in the
  [Git workflow](../development/git-workflow.md).
- Automatically delete head branches SHOULD be enabled.
- Private vulnerability reporting SHOULD be enabled (see
  [SECURITY.md](../../SECURITY.md)).

## 7. Verification

After configuration, the following MUST be verified:

- Direct pushes to `release` are rejected.
- Force pushes to `dev` and `release` are rejected.
- Merges without a passing CI check are rejected.
- Merges without the required approvals are rejected.
