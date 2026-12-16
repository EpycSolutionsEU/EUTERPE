# Agent Role Definitions

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the standard role model for agents and indexes the
individual role definitions. Concrete role files live in the
[roles/](roles) directory.

## 2. Required content of a role

Every role definition MUST specify:

- a unique name;
- scope of work;
- responsibilities;
- permitted activities;
- prohibited activities;
- required permissions;
- expected outputs;
- review requirements;
- escalation rules.

## 3. Role index

| Role | Focus | Definition |
| --- | --- | --- |
| Developer | Implementation and maintenance of software. | [roles/developer.md](roles/developer.md) |
| Reviewer | Independent review of changes, architecture and code quality. | [roles/reviewer.md](roles/reviewer.md) |
| Tester | Test planning, execution and defect identification. | [roles/tester.md](roles/tester.md) |
| Researcher | Research, technical evaluation and source analysis. | [roles/researcher.md](roles/researcher.md) |
| Security | Security checks, threat modeling and vulnerability analysis. | [roles/security.md](roles/security.md) |
| Documentation | Creation and maintenance of technical documentation. | [roles/documentation.md](roles/documentation.md) |
| Infrastructure | Controlled management of development and operational infrastructure. | [roles/infrastructure.md](roles/infrastructure.md) |
| Orchestrator | Coordination of multiple agents, task allocation and progress control. | [roles/orchestrator.md](roles/orchestrator.md) |

## 4. Role assignment rules

- An agent MUST operate within an explicitly assigned role.
- An agent MUST NOT assume all roles merely because it is technically capable.
- Roles with an independence requirement (for example Reviewer) MUST NOT be
  performed by the same agent that produced the work under review.
- One agent MAY hold more than one role only if the combination does not remove a
  required independent review or create a conflict of interest.
- Role assignment MUST be recorded and scoped to the task.

## 5. Permissions per role

- Each role states its default permission requirements.
- Effective permissions are still bounded by
  [PERMISSIONS.md](PERMISSIONS.md) and the task.
- A role MUST NOT grant permissions that exceed the assigned task scope.

## 6. Escalation

- Every role MUST define when it escalates and to whom.
- Escalations follow [HUMAN_OVERSIGHT.md](HUMAN_OVERSIGHT.md).

## 7. Relationship to other documents

- Governance and multi-agent rules: [GOVERNANCE.md](GOVERNANCE.md).
- Permission model: [PERMISSIONS.md](PERMISSIONS.md).
- Agent template: [templates/agent-definition.md](templates/agent-definition.md).
