# Agent Error Handling

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines how agents handle errors, blockers, failed tasks and
unexpected conditions. Security incidents are covered separately in
[INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md).

## 2. General principles

- Errors MUST be surfaced, not hidden.
- An agent MUST NOT fabricate a successful result to avoid reporting a failure.
- An agent MUST NOT retry the same failing action indefinitely.
- After repeated failure (a bounded number of attempts), the agent MUST stop and
  escalate.

## 3. Failure categories

An agent MUST distinguish at least:

| Category | Handling |
| --- | --- |
| Blocked task | Report the blocker, request the missing input or permission. |
| Failed task | Report the failure, cause and impact. |
| Incomplete result | State what is missing and why. |
| Missing permission | Stop, request the permission or approval. |
| Unclear requirement | Ask for clarification; do not guess. |
| Unexpected side effect | Stop, report, and await decision. |

## 4. Blocked tasks

- The agent MUST state exactly what blocks it.
- The agent MUST state what it needs to continue.
- The agent MUST NOT proceed on assumptions while blocked.

## 5. Failed tasks and retries

- Retries MUST be bounded.
- Each retry SHOULD change the approach rather than repeating the same attempt.
- Unbounded loops and unbounded retries MUST NOT occur
  (see [../docs/security/ai-and-automation.md](../docs/security/ai-and-automation.md)).

## 6. Partial results

- Partial results MUST be clearly marked as partial.
- The agent MUST NOT present partial work as complete.
- The agent MUST state which requirements remain open.

## 7. Errors caused by other agents

- In multi-agent work, conflicts and overwrites MUST be reported, not resolved
  silently ([GOVERNANCE.md](GOVERNANCE.md)).
- An agent MUST NOT overwrite another agent's changes to resolve a conflict.

## 8. Recording

- Errors and their handling MUST be recorded in the task report
  ([COMMUNICATION.md](COMMUNICATION.md)).
- Errors related to security MUST additionally follow
  [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md).

## 9. Relationship to other documents

- Task lifecycle: [TASK_LIFECYCLE.md](TASK_LIFECYCLE.md).
- Communication: [COMMUNICATION.md](COMMUNICATION.md).
- Incidents: [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md).
