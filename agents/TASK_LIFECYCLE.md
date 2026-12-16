# Agent Task Lifecycle

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines a uniform lifecycle for agent tasks. Every task MUST have
a traceable status at all times.

## 2. Lifecycle stages

Every task MUST pass through the following stages, in order:

1. **Task Received** - the task and its owner are identified.
2. **Context Analysis** - the agent analyzes the repository and task context.
3. **Permission Verification** - the agent verifies its permissions
   ([PERMISSIONS.md](PERMISSIONS.md)).
4. **Task Planning** - the agent plans the steps and required checks.
5. **Execution** - the agent performs the work.
6. **Validation** - the agent runs the required checks
   ([TESTING.md](TESTING.md)).
7. **Review** - the result is reviewed as required.
8. **Reporting** - the agent reports per [COMMUNICATION.md](COMMUNICATION.md).
9. **Completion** - the task is closed with a traceable status.

The reusable format for describing a task is
[templates/task-definition.md](templates/task-definition.md).

## 3. Status

- Every task MUST have a status (for example open, blocked, in progress, in
  review, done, cancelled).
- A status change MUST be traceable.
- An agent MUST NOT mark a task done while essential requirements are open.

## 4. Handling special situations

An agent MUST define and follow handling for:

- blocked tasks;
- failed tasks;
- incomplete results;
- missing permissions;
- unclear requirements;
- unexpected side effects.

Detailed rules are in [ERROR_HANDLING.md](ERROR_HANDLING.md).

## 5. Completion criteria

A task MAY be marked complete only when:

- all essential requirements are met;
- required checks were actually run;
- the required report exists;
- required approvals were obtained;
- remaining risks and open points are documented.

## 6. Handover between agents

- When a task passes between agents, the handover MUST include the current
  status, the work done and the required context
  ([GOVERNANCE.md](GOVERNANCE.md)).
- The receiving agent MUST validate the handed-over result before relying on it.

## 7. Relationship to other documents

- Autonomy and stopping points: [AUTONOMY.md](AUTONOMY.md).
- Reporting: [COMMUNICATION.md](COMMUNICATION.md).
- Recordkeeping: [AUDITABILITY.md](AUDITABILITY.md).
