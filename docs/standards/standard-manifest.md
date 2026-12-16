# Standard Manifest and Verification

> **Status:** Binding
> **Scope:** The EpycSolutions Group Development Standard repository
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This document is the inventory of the standard and the record of its
self-verification. It lists every created file, its function, and the open
prerequisites that require real project data.

## 2. File inventory

### 2.1 Repository root

| File | Function |
| --- | --- |
| `README.md` | Entry point following the README standard. |
| `CONTRIBUTING.md` | Contribution process and conventions. |
| `CONTRIBUTORS.md` | Transparent contributor list (initialized empty). |
| `CODE_OF_CONDUCT.md` | Community code of conduct. |
| `SECURITY.md` | Security policy and vulnerability reporting process. |
| `SUPPORT.md` | Central support, contact and community channels. |
| `CHANGELOG.md` | Changelog following Keep a Changelog. |
| `LICENSE.md` | Repository license (EpycSolutions Group Public Source License). |
| `AGENTS.md` | Entry point for AI agents (EpycSolutions Group Agent Governance Standard). |
| `.editorconfig` | Formatting and encoding rules. |
| `.gitattributes` | Line endings, binary handling, merge rules. |
| `.gitignore` | Ignored files and directories. |

### 2.2 `.github/`

| File | Function |
| --- | --- |
| `.github/PULL_REQUEST_TEMPLATE.md` | Standardized pull request content and checklist. |
| `.github/labels.yml` | Machine-readable label definitions. |
| `.github/ISSUE_TEMPLATE/bug_report.yml` | Bug report form. |
| `.github/ISSUE_TEMPLATE/feature_request.yml` | Feature request form. |
| `.github/ISSUE_TEMPLATE/task.yml` | Task form. |
| `.github/ISSUE_TEMPLATE/improvement.yml` | Improvement form. |
| `.github/ISSUE_TEMPLATE/documentation.yml` | Documentation form. |
| `.github/ISSUE_TEMPLATE/config.yml` | Issue template configuration. |
| `.github/workflows/ci.yml` | Base CI workflow. |
| `.github/workflows/pr-validation.yml` | Pull request validation workflow. |

### 2.3 `docs/standards/`

| File | Function |
| --- | --- |
| `engineering-constitution.md` | Supreme binding principles. |
| `standard-hierarchy.md` | Authority levels and deviation process. |
| `technology-openness.md` | Technology independence and selection criteria. |
| `architecture-and-engineering.md` | Architecture and engineering requirements. |
| `frontend-and-ux.md` | UI quality standard. |
| `internationalization.md` | i18n requirements. |
| `database-and-data-management.md` | Data and database requirements. |
| `api-and-integration.md` | API and integration requirements. |
| `testing-and-quality-assurance.md` | Test levels and expectations. |
| `documentation-standard.md` | Documentation and README standard. |
| `labels.md` | Label system documentation. |
| `product-governance.md` | Roles, responsibilities, approvals. |
| `compliance-and-legal.md` | Legal requirement categories. |
| `repository-foundation.md` | Required repository structure. |
| `standard-manifest.md` | This inventory and verification. |

### 2.4 `docs/development/`, `docs/operations/`, `docs/security/`, `docs/architecture/`

| File | Function |
| --- | --- |
| `development/project-initialization.md` | Initialization flow for new projects. |
| `development/git-workflow.md` | Git workflow. |
| `development/dependency-and-open-source.md` | Dependency and OSS management. |
| `operations/ci-cd.md` | CI/CD requirements. |
| `operations/branch-protection.md` | Required GitHub branch protection. |
| `operations/devops-and-infrastructure.md` | DevOps and infrastructure. |
| `operations/release-and-lifecycle.md` | Release and lifecycle. |
| `security/security-and-privacy.md` | Security and privacy requirements. |
| `security/ai-and-automation.md` | AI and automation requirements. |
| `architecture/README.md` | Architecture documentation and ADR process. |
| `architecture/adr/0000-template.md` | ADR template. |

### 2.5 `agents/`

The Agent Governance Standard files. `AGENTS.md` in the repository root routes
agents into this directory; every detailed rule has exactly one home file here.

| File | Function |
| --- | --- |
| `agents/README.md` | Overview and navigation of the agent rule set. |
| `agents/GOVERNANCE.md` | Governance architecture, principles, hierarchy, multi-agent rules. |
| `agents/PERMISSIONS.md` | Permission levels and assignment model. |
| `agents/SECURITY.md` | Agent security and prompt-injection protection. |
| `agents/PRIVACY.md` | Privacy rules for personal and confidential data. |
| `agents/DATA_HANDLING.md` | Data classification and handling. |
| `agents/AUTONOMY.md` | Autonomy levels and when to stop. |
| `agents/HUMAN_OVERSIGHT.md` | Human oversight and control points. |
| `agents/APPROVALS.md` | Approval system. |
| `agents/DEVELOPMENT.md` | Rules for coding and development agents. |
| `agents/GIT.md` | Git and repository rules. |
| `agents/TESTING.md` | Testing and validation requirements. |
| `agents/DOCUMENTATION.md` | Documentation rules for agents. |
| `agents/COMMUNICATION.md` | Communication and reporting standard. |
| `agents/TOOL_USAGE.md` | Tool, network and external-access rules. |
| `agents/ERROR_HANDLING.md` | Handling of errors, blockers and failures. |
| `agents/AUDITABILITY.md` | Logging and traceability. |
| `agents/TASK_LIFECYCLE.md` | Uniform task lifecycle. |
| `agents/ROLE_DEFINITIONS.md` | Role model and index of role definitions. |
| `agents/INCIDENT_RESPONSE.md` | Incident response process. |
| `agents/EXCEPTIONS.md` | Exception process. |
| `agents/templates/agent-definition.md` | Agent definition template. |
| `agents/templates/task-definition.md` | Task definition template. |
| `agents/templates/approval-request.md` | Approval request template. |
| `agents/templates/agent-report.md` | Agent report template. |
| `agents/templates/incident-report.md` | Incident report template. |
| `agents/roles/developer.md` | Developer role definition. |
| `agents/roles/reviewer.md` | Reviewer role definition. |
| `agents/roles/tester.md` | Tester role definition. |
| `agents/roles/researcher.md` | Researcher role definition. |
| `agents/roles/security.md` | Security role definition. |
| `agents/roles/documentation.md` | Documentation role definition. |
| `agents/roles/infrastructure.md` | Infrastructure role definition. |
| `agents/roles/orchestrator.md` | Orchestrator role definition. |

## 3. Open prerequisites (require real data)

The following placeholders MUST be replaced with real data before publication.
They MUST NOT be published as if they were real:

| Placeholder | Location | Required data |
| --- | --- | --- |
| `OWNER/REPO` | `.github/ISSUE_TEMPLATE/config.yml` | Real repository owner and name. |
| `OWNER/REPO` | `README.md` (CI badge comment) | Real repository owner and name. |
| Supported versions table | `SECURITY.md` | Real supported versions. |

The EpycSolutions Group contact values (`support@epycsolutions-group.eu`,
`contact@epycsolutions-group.eu` and the official Discord invite) in `README.md`,
`SUPPORT.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and the
issue templates are central standard values. They are **not** placeholders and
MUST NOT be replaced with invented project addresses.

## 4. Self-verification

| Question | Result |
| --- | --- |
| Are all documents complete? | Yes - all required documents were created. |
| Are all rules unambiguous and verifiable? | Yes - rules use normative keywords (MUST/SHOULD/MAY). |
| Are the binding levels consistent? | Yes - defined once in the Constitution and applied throughout. |
| Is the Git workflow free of contradictions? | Yes - `dev` is default; `release` is protected; force pushes prohibited. |
| Are the Issue Forms syntactically valid? | Yes - valid GitHub Issue Forms YAML; validated by CI. |
| Are GitHub Actions executable? | Yes - base checks use only tools available on hosted runners. |
| Are the README requirements complete? | Yes - 21 required sections defined in the Documentation Standard. |
| Is `CONTRIBUTORS.md` present? | Yes - initialized with an empty, usable template. |
| Is the Code of Conduct complete? | Yes - Contributor Covenant based, with an enforcement process. |
| Is `.gitignore` sensible and safe? | Yes - secrets and local data ignored; required files not ignored. |
| Are `.editorconfig` and `.gitattributes` consistent? | Yes - LF default, explicit CRLF exceptions, binary handling. |
| Is a license in place? | Yes - `LICENSE.md` holds the EpycSolutions Group Public Source License. |
| Are CI and branch protection requirements traceable? | Yes - documented in `operations/`. |
| Is the standard technology independent? | Yes - no language, framework or database is mandated. |
| Is the standard extensible for future projects? | Yes - deviations and technology guidelines can be added. |
| Does initialization work with an empty repository? | Yes - defined in `development/project-initialization.md`. |
| Are agent rules provided automatically on initialization? | Yes - `AGENTS.md` and `agents/` are part of the foundation (see `development/project-initialization.md`). |
| Is the Agent Governance Standard consistent with this standard? | Yes - it extends it and defers to it; the stricter rule applies on overlap. |
| Does every agent rule have exactly one home document? | Yes - `AGENTS.md` routes, the files under `agents/` hold the rules. |
| Are agent rules system independent? | Yes - defined in `agents/GOVERNANCE.md`; no tool is trusted by default. |
| Are the group contact details consistent? | Yes - the same EpycSolutions Group support, contact and Discord values are used in `README.md`, `SUPPORT.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and the issue templates. |

## 5. Conditions that require manual action

The following cannot be enforced by repository files alone and MUST be
configured manually in GitHub:

- Branch protection for `dev` and `release` (see
  [Branch Protection](../operations/branch-protection.md)).
- Setting `dev` as the default branch.
- Enabling private vulnerability reporting.
- Applying `.github/labels.yml` to the repository.
- Adding `CODEOWNERS` if required reviews from code owners are used.
