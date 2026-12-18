# Documentation

This directory contains the EpycSolutions Group Development Standard and its project
documentation. Start with the
[Engineering Constitution](standards/engineering-constitution.md) - it has the
highest authority within the standard.

## Index

### Standards (`docs/standards/`)

| Document | Topic |
| --- | --- |
| [Engineering Constitution](standards/engineering-constitution.md) | Binding principles and normative keywords |
| [Standard Hierarchy](standards/standard-hierarchy.md) | Levels of authority and deviation process |
| [Technology Openness](standards/technology-openness.md) | Technology-independent rules and selection criteria |
| [Architecture and Engineering](standards/architecture-and-engineering.md) | Architecture, clean code, error handling, logging |
| [Frontend and UX](standards/frontend-and-ux.md) | UI quality, accessibility, states, design tokens |
| [Internationalization](standards/internationalization.md) | i18n architecture and formatting |
| [Database and Data Management](standards/database-and-data-management.md) | Modeling, migrations, integrity, retention |
| [API and Integration](standards/api-and-integration.md) | REST, versioning, errors, idempotency, webhooks |
| [Testing and Quality Assurance](standards/testing-and-quality-assurance.md) | Test levels and minimum expectations |
| [Documentation Standard](standards/documentation-standard.md) | Documentation and README requirements |
| [Label System](standards/labels.md) | Uniform labels |
| [Product Governance](standards/product-governance.md) | Responsibilities and approvals |
| [Compliance and Legal](standards/compliance-and-legal.md) | Legal requirement categories |
| [Repository Foundation](standards/repository-foundation.md) | Required repository structure |
| [Standard Manifest](standards/standard-manifest.md) | Inventory and self-verification |

### Development (`docs/development/`)

| Document | Topic |
| --- | --- |
| [Project Initialization](development/project-initialization.md) | Bootstrapping new repositories |
| [Git Workflow](development/git-workflow.md) | Branches, commits, reviews, merges |
| [Dependency and Open Source Management](development/dependency-and-open-source.md) | Dependencies, licenses, supply chain |
| [EUTERPE Implementation Report](development/implementation-report.md) | Project record: implemented features and limitations |
| [EUTERPE Integration Report](development/integration-report.md) | Project record: adoption of the group standard |

### Operations (`docs/operations/`)

| Document | Topic |
| --- | --- |
| [CI/CD](operations/ci-cd.md) | Workflows and CI security |
| [Branch Protection](operations/branch-protection.md) | Required GitHub settings |
| [DevOps and Infrastructure](operations/devops-and-infrastructure.md) | Environments, deployment, observability |
| [Release and Lifecycle](operations/release-and-lifecycle.md) | Stages, versioning, deprecation, EOL |
| [EUTERPE Releases](operations/euterpe-releases.md) | Project release pipeline, signing and updater feed |
| [EUTERPE Backend Deployment](operations/euterpe-backend-deployment.md) | Local Docker setup and server hosting of the central backend |

### Security (`docs/security/`)

| Document | Topic |
| --- | --- |
| [Security and Privacy](security/security-and-privacy.md) | Authentication, encryption, threats |
| [AI and Automation](security/ai-and-automation.md) | AI features and autonomous agents |

### Architecture (`docs/architecture/`)

| Document | Topic |
| --- | --- |
| [Architecture Documentation](architecture/README.md) | Architecture overview and ADR process |
| [ADR Template](architecture/adr/0000-template.md) | Template for decision records |
| [ADR 0001](architecture/adr/0001-mandatory-central-backend.md) | The central backend is mandatory for its scoped features |

### Agent Governance (`agents/`)

The Agent Governance Standard defines how AI agents act on EpycSolutions Group
projects. [`AGENTS.md`](../AGENTS.md) is the entry point that routes agents to
these documents.

| Document | Topic |
| --- | --- |
| [Agent Governance Entry Point](../AGENTS.md) | Rule-loading process, task-to-document map, principles |
| [Agent Rules Overview](../agents/README.md) | Navigation of the agent rule set |
| [Governance](../agents/GOVERNANCE.md) | Architecture, principles, hierarchy, multi-agent rules |
| [Permissions](../agents/PERMISSIONS.md) | Permission levels 0-4 and assignment |
| [Security](../agents/SECURITY.md) | Prompt injection and agent boundaries |
| [Privacy](../agents/PRIVACY.md) | Privacy rules for agents |
| [Data Handling](../agents/DATA_HANDLING.md) | Data classification and handling |
| [Autonomy](../agents/AUTONOMY.md) | Autonomy levels and when to stop |
| [Human Oversight](../agents/HUMAN_OVERSIGHT.md) | Human control points |
| [Approvals](../agents/APPROVALS.md) | Approval system |
| [Development](../agents/DEVELOPMENT.md) | Rules for coding agents |
| [Git](../agents/GIT.md) | Git and repository rules |
| [Testing](../agents/TESTING.md) | Testing and validation |
| [Documentation](../agents/DOCUMENTATION.md) | Documentation rules |
| [Communication](../agents/COMMUNICATION.md) | Reporting standard |
| [Tool Usage](../agents/TOOL_USAGE.md) | Tools, network, external access |
| [Error Handling](../agents/ERROR_HANDLING.md) | Errors, blockers, failures |
| [Auditability](../agents/AUDITABILITY.md) | Logging and traceability |
| [Task Lifecycle](../agents/TASK_LIFECYCLE.md) | Uniform task lifecycle |
| [Role Definitions](../agents/ROLE_DEFINITIONS.md) | Role model and index |
| [Incident Response](../agents/INCIDENT_RESPONSE.md) | Incident process |
| [Exceptions](../agents/EXCEPTIONS.md) | Exception process |
| [Templates](../agents/templates) | Agent, task, approval, report, incident templates |
| [Roles](../agents/roles) | Individual role definitions |
