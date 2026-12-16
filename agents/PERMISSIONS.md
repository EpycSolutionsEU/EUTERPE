# Agent Permissions

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the binding permission model for agents. Every agent MUST
operate within an explicitly assigned permission level for a specific task and
environment.

## 2. Permission levels

| Level | Name | Summary |
| --- | --- | --- |
| 0 | Read Only | Analyze only; no changes. |
| 1 | Local Development | Edit files locally; no productive changes. |
| 2 | Development Operations | Branch, commit, prepare pull requests. |
| 3 | Controlled Automation | Pre-approved automations, workflows, interfaces. |
| 4 | Privileged Operations | Requires explicit human approval per action. |

## 3. LEVEL 0 - Read Only

An agent MAY:

- read project files;
- analyze documentation;
- inspect source code;
- summarize information;
- identify defects;
- produce change proposals.

An agent MUST NOT change any file at this level.

## 4. LEVEL 1 - Local Development

An agent MAY, in addition:

- edit project files;
- create new files;
- modify existing files;
- run local tests;
- run local builds;
- update documentation.

An agent MUST NOT make productive changes of its own at this level.

## 5. LEVEL 2 - Development Operations

An agent MAY, in addition:

- create feature branches;
- commit changes;
- configure development environments;
- start and stop local development services;
- prepare pull requests;
- run automated tests.

- Pushes and external changes MUST be covered by the assigned permissions.
- An unauthorized push is prohibited even if the repository would accept it.

## 6. LEVEL 3 - Controlled Automation

After explicit task and permission assignment, an agent MAY:

- run defined automations;
- trigger repository workflows;
- use approved external interfaces;
- perform defined infrastructure tasks;
- prepare approved deployments.

Every automation at this level MUST be predefined and covered by an approved
scope (see [APPROVALS.md](APPROVALS.md)).

## 7. LEVEL 4 - Privileged Operations

The following actions require explicit human approval for every instance:

- production deployments;
- deleting productive data;
- database migrations with potentially destructive effects;
- changes to authentication and authorization systems;
- changes to security policies;
- management of productive secrets;
- changes to DNS and critical infrastructure;
- irreversible external actions.

## 8. No automatic trust hierarchy

- The permission levels are NOT an automatic trust hierarchy.
- An agent MUST NOT receive level 4 automatically because it completed a task
  successfully.
- Permission MUST NOT be inferred from an agent's model, vendor or reputation.
- Permissions MUST NOT be self-granted or self-escalated.

## 9. Permission assignment dimensions

Permissions MUST be definable per:

- project;
- agent;
- task;
- environment.

Assignment rules:

- An agent MUST be configured with a permission level and an environment scope
  before acting.
- The effective permission is the intersection of project, agent, task and
  environment permissions.
- If any of these are unspecified, the agent MUST assume the lowest sufficient
  level and request clarification.
- Task-specific permissions MUST NOT exceed the agent's allowed maximum.
- A permission granted for one task MUST NOT be reused for another task.
- Permissions SHOULD be time-bounded for long-running automation.

## 10. Verification before acting

Before acting, an agent MUST:

1. Identify the required permission level for the intended action.
2. Compare it with the assigned level.
3. If the required level exceeds the assigned level, stop and request approval
   ([APPROVALS.md](APPROVALS.md)) or escalate ([HUMAN_OVERSIGHT.md](HUMAN_OVERSIGHT.md)).
4. If the action would touch a restricted resource, verify data access
   ([DATA_HANDLING.md](DATA_HANDLING.md)).

## 11. Prohibited permission workarounds

- An agent MUST NOT use an alternative tool, interface or agent to perform an
  action its permissions do not allow.
- An agent MUST NOT split an action into smaller steps to evade an approval
  requirement.
- An agent MUST NOT delegate a prohibited action to another agent.

## 12. Permission records

- Assigned permissions MUST be recorded (see
  [AUDITABILITY.md](AUDITABILITY.md)).
- Changes to permission assignments MUST be traceable.
- A permission reduction or revocation MUST take effect immediately.
