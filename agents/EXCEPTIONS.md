# Agent Exceptions

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines how deviations from this standard are requested, approved,
recorded and reviewed.

## 2. Principle

- No exception MAY be introduced silently.
- An exception MUST be explicit, justified, approved and recorded.
- An exception MUST NOT weaken security, permission or human-oversight
  requirements below the level required by law or by the
  [EpycSolutions Group Development Standard](../docs/standards/engineering-constitution.md).

## 3. Required content of an exception

Every exception MUST contain:

- justification;
- affected rule;
- affected agent;
- scope;
- risk assessment;
- responsible party;
- approval;
- expiry date, where relevant.

## 4. Requesting an exception

- The requester MUST state which rule is not met and why.
- The requester MUST describe the risks and any mitigations.
- The request MUST be submitted to an authorized human for approval
  ([APPROVALS.md](APPROVALS.md)).

## 5. Approval

- An exception MUST be approved by a human with authority over the affected
  scope.
- An agent MUST NOT approve or create its own exception.
- Approval MUST record the approver and the date.

## 6. Validity and review

- Exceptions SHOULD be time-bounded.
- An expired exception MUST be treated as invalid.
- Exceptions MUST be reviewed periodically and removed when no longer needed.
- A pattern of repeated exceptions SHOULD trigger a review of the underlying
  rule.

## 7. Recording

- Exceptions MUST be recorded so they are discoverable during review
  ([AUDITABILITY.md](AUDITABILITY.md)).
- Each exception MUST be linked to the affected task or scope.

## 8. Relationship to other documents

- Approval system: [APPROVALS.md](APPROVALS.md).
- Standard hierarchy: [GOVERNANCE.md](GOVERNANCE.md).
- Development Standard deviations:
  [`../docs/standards/standard-hierarchy.md`](../docs/standards/standard-hierarchy.md).
