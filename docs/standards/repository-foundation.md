# Repository Foundation

> **Status:** Binding
> **Scope:** All EpycSolutions Group repositories
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines the mandatory repository structure. Additional files MAY
be added where they serve a real purpose. Empty directories without a purpose
MUST NOT be created.

## 2. Required structure

```text
.
├── .github/
│   ├── ISSUE_TEMPLATE/
│   │   ├── bug_report.yml
│   │   ├── feature_request.yml
│   │   ├── task.yml
│   │   ├── improvement.yml
│   │   ├── documentation.yml
│   │   └── config.yml
│   ├── workflows/
│   │   ├── ci.yml
│   │   └── pr-validation.yml
│   ├── labels.yml
│   └── PULL_REQUEST_TEMPLATE.md
├── docs/
│   ├── architecture/
│   ├── development/
│   ├── operations/
│   ├── security/
│   └── standards/
├── agents/
│   ├── templates/
│   └── roles/
├── README.md
├── CONTRIBUTING.md
├── CONTRIBUTORS.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
├── SUPPORT.md
├── CHANGELOG.md
├── LICENSE.md
├── AGENTS.md
├── .editorconfig
├── .gitattributes
└── .gitignore
```

## 3. License

- This repository is licensed under the EpycSolutions Group Public Source
  License, Version 1.0 (see [`LICENSE.md`](../../LICENSE.md)).
- A `LICENSE` file MUST be added **only** if a license already exists or is
  provided separately.
- The standard MUST NOT create a `LICENSE` file on its own.
- The standard MUST NOT modify an existing license without an explicit decision.
- If no license exists, the project documentation MUST state that a license must
  be provided before publication.

## 4. Purpose of each element

| Element | Purpose |
| --- | --- |
| `.github/ISSUE_TEMPLATE/` | Standardized issue intake. |
| `.github/workflows/` | CI and pull request validation. |
| `.github/labels.yml` | Label definitions. |
| `.github/PULL_REQUEST_TEMPLATE.md` | Standardized pull request content. |
| `docs/architecture/` | Architecture overview and ADRs. |
| `docs/development/` | Development, Git and dependency guidance. |
| `docs/operations/` | CI/CD, DevOps and release documentation. |
| `docs/security/` | Security, privacy and AI standards. |
| `docs/standards/` | Binding engineering standards. |
| `AGENTS.md` | Entry point that routes AI agents to the agent rules. |
| `agents/` | Agent Governance Standard rules, templates and role definitions. |
| `SUPPORT.md` | Central support, contact and community channels. |
| Root documents | Community, security and process documents. |

## 5. Rules

- Source directory layout is project specific and MUST be documented in the
  README.
- Existing, working configurations MUST be preserved during initialization.
- The foundation MUST remain consistent: a required file MUST NOT be missing.
- Additional directories MUST serve a documented purpose.
- `AGENTS.md` and `agents/` MUST be present so that agent rules are provided
  automatically on initialization (see the
  [Agent Governance Standard](../../AGENTS.md)).
