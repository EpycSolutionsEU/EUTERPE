# CI/CD

> **Status:** Binding
> **Scope:** All EpycSolutions Group repositories
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

Every repository receives a basic CI infrastructure. GitHub Actions is the
standardized baseline. CI MUST be meaningful and executable even in a fully
empty repository.

## 2. Provided workflows

### 2.1 `ci.yml`

Runs on:

- Pull requests targeting `dev` and `release`.
- Pushes to `dev` and `release`.

Performs:

- Repository foundation checks (required files).
- Documentation structure checks (required directories).
- YAML validation of workflow and documentation files.
- Editor and Git configuration presence checks.
- Stack detection, preparing build, lint, typecheck and test steps.

### 2.2 `pr-validation.yml`

Validates that a pull request meets the process requirements:

- A meaningful pull request description is present.
- A related issue is referenced.
- Required template sections are present.
- The pre-merge checklist is acknowledged.

## 3. Stack-specific jobs

- Build, lint, typecheck and test jobs MUST be enabled only for a detected stack.
- Build commands for unknown technologies MUST NOT be invented.
- When no stack is present, only repository-level checks MUST run.
- Additional workflows MAY be added if they serve a clear purpose.

## 4. Security requirements for CI

- GitHub Actions permissions MUST be minimal (default `contents: read`).
- Secrets MUST NOT be hard coded. Use GitHub Secrets.
- Action versions MUST be controlled (pinned major versions or commit SHAs).
- Unnecessary external services MUST NOT be used.
- Uncontrolled deployments MUST NOT be performed.
- Automatic production deployments MUST NOT happen without explicit project
  configuration and approval.

## 5. Permissions model

| Workflow | Permissions |
| --- | --- |
| `ci.yml` | `contents: read` |
| `pr-validation.yml` | `contents: read`, `pull-requests: read` |

Additional permissions MUST be justified and scoped to the narrowest possible
level.

## 6. Branch protection and status checks

CI results MUST be enforced through branch protection. The required status
checks and settings are documented in
[Branch Protection](branch-protection.md). Passing CI is a precondition for
merge into `dev` and `release`.

## 7. Concurrency and cost

- Workflows SHOULD cancel superseded runs for the same branch
  (`concurrency` with `cancel-in-progress`).
- Long-running or expensive jobs MUST be justified.
- Caching SHOULD be used where it significantly reduces runtime.

## 8. Adding a stack

When a stack is detected:

1. Enable the corresponding job in `ci.yml`.
2. Replace placeholder commands with real commands.
3. Keep the foundation checks enabled.
4. Document the checks in the project README.
