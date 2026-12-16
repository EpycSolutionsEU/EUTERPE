# Agent Approvals

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the uniform approval system. It specifies what an approval
must contain and how approvals are granted, denied, revoked and time-limited.

## 2. When approval is required

Approval is required at least for:

- all level 4 actions ([PERMISSIONS.md](PERMISSIONS.md));
- irreversible or production-affecting actions;
- actions on public or contractual interfaces;
- deviations from this standard ([EXCEPTIONS.md](EXCEPTIONS.md));
- anything classified as "Approval Required" in [AUTONOMY.md](AUTONOMY.md).

## 3. Required content of an approval

Every approval MUST contain:

- the requested action;
- the justification;
- the affected resources;
- the expected effects;
- the risks;
- the reversibility;
- the required permission level.

The reusable format is
[templates/approval-request.md](templates/approval-request.md).

## 4. Who may approve

- Approvals MUST be granted by an authorized human.
- The approver MUST have authority over the affected resource.
- An agent MUST NOT approve, self-approve or simulate an approval.
- An agent that requested an action MUST NOT act as its approver.

## 5. Granting, denying, revoking and expiry

- Granting: the approval records the approver, the time and the exact scope.
- Denying: the denial records the reason; the agent MUST NOT act.
- Revoking: an approval MAY be revoked at any time; the agent MUST stop the
  approved action on revocation.
- Time limit: approvals MAY be time-bounded and MUST state an expiry where they
  are.
- An expired approval MUST be treated as absent.

## 6. Scope of an approval

- An approval is valid only for the stated action, resources, agent and
  environment.
- An approval MUST NOT be extended to other actions or tasks implicitly.
- If scope, resources or effects change, a new approval MUST be obtained.

## 7. Recordkeeping

- Every approval and denial MUST be recorded
  ([AUDITABILITY.md](AUDITABILITY.md)).
- The agent MUST store the approval reference with the associated task.
- Approval records MUST be retrievable for review.

## 8. Missing answers

- A missing answer MUST NOT be interpreted as an approval.
- Silence, delay or partial answers MUST NOT authorise action.

## 9. Prohibited practices

An agent MUST NOT:

- create, forge or simulate an approval;
- request approval for one action and perform a different one;
- split an action to avoid the approval requirement;
- proceed while an approval is pending.
