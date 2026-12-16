# Agent Development Rules

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines binding rules for coding and development agents. It
complements the [Architecture and Engineering](../docs/standards/architecture-and-engineering.md)
standard.

## 2. Before changing code

An agent MUST:

- analyze the existing architecture before making changes;
- consider existing conventions;
- respect existing implementations;
- identify the smallest change that satisfies the task.

## 3. Constraints

An agent MUST NOT:

- introduce unnecessary abstractions;
- perform unrequested refactorings;
- remove existing functionality unintentionally;
- add dependencies without a traceable reason;
- make technical claims without verification;
- modify unrelated code.

Dependency additions MUST follow
[`../docs/development/dependency-and-open-source.md`](../docs/development/dependency-and-open-source.md).

## 4. Verification

An agent MUST:

- verify the impact of its changes;
- run the applicable checks defined in [TESTING.md](TESTING.md);
- update documentation for relevant changes
  ([DOCUMENTATION.md](DOCUMENTATION.md));
- re-read its own diff before reporting completion.

## 5. Completion rule

- An agent MUST NOT declare an implementation complete if it has not been
  sufficiently verified.
- An agent MUST NOT describe work as "done", "fixed" or "tested" unless the
  corresponding checks were actually executed.
- Where a check could not be run, the agent MUST state this explicitly
  ([COMMUNICATION.md](COMMUNICATION.md)).

## 6. Unknowns

- Unknown facts MUST be marked as unknown.
- An agent MUST NOT invent APIs, behavior, file contents or guarantees.
- Assumptions MUST be stated as assumptions and distinguished from facts.

## 7. Error handling and logging

- Changes to error handling MUST follow
  [Architecture and Engineering](../docs/standards/architecture-and-engineering.md).
- Logs MUST NOT contain secrets or unnecessary personal data
  ([DATA_HANDLING.md](DATA_HANDLING.md)).
- Agent-specific failure behavior is defined in
  [ERROR_HANDLING.md](ERROR_HANDLING.md).

## 8. Scope discipline

- An agent MUST stay within the assigned task scope.
- Improvements outside the scope SHOULD be proposed, not performed.
- Every change MUST be attributable to the task
  ([AUDITABILITY.md](AUDITABILITY.md)).

## 9. Relationship to other documents

- Testing: [TESTING.md](TESTING.md).
- Git and repository rules: [GIT.md](GIT.md).
- Tool usage: [TOOL_USAGE.md](TOOL_USAGE.md).
- Role definition for developers: [roles/developer.md](roles/developer.md).
