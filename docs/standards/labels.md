# Label System

> **Status:** Binding
> **Scope:** All EpycSolutions Group repositories
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This document defines the uniform label system. The machine-readable source of
truth is [`.github/labels.yml`](../../.github/labels.yml). Labels MUST be applied
consistently so that issues and pull requests are filterable and reportable.

## 2. Label groups

### 2.1 Type labels (exactly one primary type)

| Label | Meaning |
| --- | --- |
| `type:bug` | A defect causing incorrect or unexpected behavior. |
| `type:feature` | A new capability. |
| `type:task` | Concrete engineering or maintenance work. |
| `type:improvement` | Optimization, refactoring or quality improvement. |
| `type:documentation` | Documentation change, gap or defect. |
| `type:security` | Security relevant work (never for public disclosure of a vulnerability). |
| `type:dependency` | Dependency addition, update or removal. |

### 2.2 Priority labels (at most one)

| Label | Meaning |
| --- | --- |
| `priority:critical` | Resolve immediately. Blocks releases or production. |
| `priority:high` | Important. Resolve in the current cycle. |
| `priority:medium` | Normal priority. Planned work. |
| `priority:low` | Low priority. Nice to have. |

### 2.3 Status labels (at most one)

| Label | Meaning |
| --- | --- |
| `status:triage` | New. Awaiting assessment. |
| `status:in-progress` | Work has started. |
| `status:blocked` | Cannot proceed due to a blocker. |
| `status:review` | Awaiting review or approval. |
| `status:completed` | Finished and verified. |

### 2.4 Area labels (one or more as applicable)

`area:frontend`, `area:backend`, `area:api`, `area:database`,
`area:infrastructure`, `area:ci`, `area:security`, `area:accessibility`,
`area:i18n`.

### 2.5 Meta labels

| Label | Meaning |
| --- | --- |
| `good first issue` | Suitable for first-time contributors. |
| `help wanted` | Community contributions are welcome. |
| `duplicate` | Already exists. |
| `invalid` | Not valid or actionable. |
| `wontfix` | Will not be worked on. |
| `breaking-change` | Introduces a backward-incompatible change. |
| `dependencies` | Dependency related change. |

## 3. Application rules

- Every issue MUST receive exactly one `type:*` label.
- Every issue SHOULD receive exactly one `priority:*` label.
- Status labels MUST reflect the current state and MUST be updated.
- New issues default to `status:triage`.
- `type:security` MUST NOT be used to publish vulnerability details; see
  [SECURITY.md](../../SECURITY.md).

## 4. Security

Security vulnerabilities MUST NOT be reported or discussed through public issues.
Public security-labeled issues are limited to security process or hardening work
that contains no exploitable information.

## 5. Maintenance

- New labels MUST be added to `.github/labels.yml` and documented here.
- Labels that are no longer used MUST be removed from both places.
- Label names MUST NOT be changed without updating all references.
