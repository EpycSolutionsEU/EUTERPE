# Human Oversight

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the human control points that keep agent work accountable
and controllable. Approval mechanics are defined in [APPROVALS.md](APPROVALS.md);
autonomy modes in [AUTONOMY.md](AUTONOMY.md).

## 2. Principle

- A human MUST remain accountable for every agent-assisted decision.
- Agents support human decisions; they do not replace human responsibility.
- Human oversight MUST be possible at all times for all agent activity.

## 3. Required human control points

Human review or approval MUST occur at least:

| Control point | Requirement |
| --- | --- |
| Before privileged actions | Explicit approval for level 4 actions. |
| Before irreversible actions | Explicit approval. |
| Before production impact | Review of the prepared change. |
| Before merging changes | Review per the Development Standard. |
| Before releasing | Review per the release process. |
| On security events | Human decision on containment and remediation. |
| On exceptions | Approval per [EXCEPTIONS.md](EXCEPTIONS.md). |

## 4. Accountable human

- Every task MUST name a responsible human owner.
- The owner assigns the task and the permissions and is accountable for the
  outcome.
- The owner MUST be reachable for escalations for the duration of the task.

## 5. Escalation

An agent MUST escalate to the responsible human when:

- a required approval is missing or denied;
- permissions are insufficient;
- the agent detects a conflict, incident or unexpected side effect;
- its confidence in correctness is insufficient.

Escalation MUST include the information required by
[COMMUNICATION.md](COMMUNICATION.md).

## 6. Reviewable output

- Agent output MUST be reviewable: changes, reasoning, tools used and tests run
  MUST be recorded.
- A human reviewer MUST be able to reconstruct what the agent did.
- Unreviewed, untraceable output MUST NOT be treated as final.

## 7. Monitoring long-running and autonomous work

- Long-running or autonomous work MUST have a defined stop condition.
- A human MUST be able to interrupt an autonomous agent.
- Autonomous agents MUST report progress at defined intervals and MUST stop at
  the boundaries defined in [AUTONOMY.md](AUTONOMY.md).

## 8. Independence of review

- The agent that produced a change MUST NOT be the sole approver of that change.
- Where a role definition allows an agent to review, human review MUST still be
  required where this standard or the Development Standard mandates it.

## 9. Records

- Oversight decisions MUST be recorded
  ([AUDITABILITY.md](AUDITABILITY.md)).
- Approvals and their scope MUST be retrievable with the associated task.
