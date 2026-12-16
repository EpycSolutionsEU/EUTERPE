# Agent Documentation

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

This directory contains the modular rule set of the EpycSolutions Group Agent
Governance Standard. It is designed so that an agent can load only the rules
that are relevant to its task.

## 1. Purpose

- Provide the complete, binding agent rule set in small, purposeful documents.
- Allow both human readers and agent systems to navigate the rules.
- Avoid duplicated rules: every rule has exactly one home document.

## 2. How to use this rule set

An agent MUST:

1. Start at [`../AGENTS.md`](../AGENTS.md).
2. Use the task-to-document map in `AGENTS.md` to identify the relevant
   documents.
3. Load those documents plus the assigned
   [role definition](ROLE_DEFINITIONS.md).
4. Verify its [permissions](PERMISSIONS.md) before acting.

Agents that cannot automatically discover files MUST follow the explicit
instructions in [`../AGENTS.md`](../AGENTS.md) instead of assuming rule
content.

## 3. Document map

| Document | Focus |
| --- | --- |
| [GOVERNANCE.md](GOVERNANCE.md) | Governance architecture, principles, hierarchy, multi-agent rules. |
| [PERMISSIONS.md](PERMISSIONS.md) | Permission levels 0-4 and assignment. |
| [SECURITY.md](SECURITY.md) | Agent security and prompt-injection protection. |
| [PRIVACY.md](PRIVACY.md) | Privacy of personal and confidential data. |
| [DEVELOPMENT.md](DEVELOPMENT.md) | Rules for coding and development agents. |
| [GIT.md](GIT.md) | Git and repository rules. |
| [TESTING.md](TESTING.md) | Testing and validation. |
| [DOCUMENTATION.md](DOCUMENTATION.md) | Documentation rules. |
| [COMMUNICATION.md](COMMUNICATION.md) | Communication and reporting. |
| [AUTONOMY.md](AUTONOMY.md) | Autonomy levels and stopping points. |
| [HUMAN_OVERSIGHT.md](HUMAN_OVERSIGHT.md) | Human control points. |
| [TOOL_USAGE.md](TOOL_USAGE.md) | Tools, network and external access. |
| [DATA_HANDLING.md](DATA_HANDLING.md) | Data classification and handling. |
| [ERROR_HANDLING.md](ERROR_HANDLING.md) | Errors, blockers and failures. |
| [AUDITABILITY.md](AUDITABILITY.md) | Logging and traceability. |
| [TASK_LIFECYCLE.md](TASK_LIFECYCLE.md) | Uniform task lifecycle. |
| [ROLE_DEFINITIONS.md](ROLE_DEFINITIONS.md) | Role model and index. |
| [APPROVALS.md](APPROVALS.md) | Approval system. |
| [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md) | Incident response. |
| [EXCEPTIONS.md](EXCEPTIONS.md) | Exception process. |

Supporting directories:

| Directory | Content |
| --- | --- |
| [templates/](templates) | Reusable templates for agents, tasks, approvals, reports and incidents. |
| [roles/](roles) | Concrete definitions for each agent role. |

## 4. Document conventions

- Every rule uses the normative keywords defined in section 5.
- Every document states its purpose, its rules and its cross-references.
- Documents MUST NOT repeat rules that belong to another document; they
  reference it instead.
- File names are stable identifiers and MUST NOT be renamed without updating
  [`../AGENTS.md`](../AGENTS.md).

## 5. Normative keywords

| Keyword | Meaning |
| --- | --- |
| **MUST** | Mandatory. |
| **MUST NOT** | Prohibited. |
| **SHOULD** | Expected; deviations MUST be justified. |
| **SHOULD NOT** | Avoided; deviations MUST be justified. |
| **MAY** | Optional. |

## 6. Precedence

- Group-wide rules (this standard) are the highest agent authority.
- Project-specific rules, agent-specific instructions and task-specific
  permissions are subordinate and MUST NOT weaken this standard.
- In a conflict, the higher level prevails (see
  [GOVERNANCE.md](GOVERNANCE.md)).
