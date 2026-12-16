# Agent Auditability

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines how agent activity MUST be made traceable.

## 2. Scope of logging

Agent activity MUST be logged appropriately, covering at least:

- task logs;
- tool calls;
- changes;
- approvals;
- errors;
- security events;
- agent identity;
- timestamps;
- results.

## 3. Minimum record content

Each activity record MUST make clear:

- which agent acted (agent identity and version);
- what was done;
- which resources were affected;
- when it happened;
- the outcome.

## 4. Traceability

- A change MUST be traceable to the task, agent and approval that produced it.
- Approvals MUST be retrievable together with the associated task.
- The record MUST allow reconstruction of what an agent did.

## 5. Privacy compliance

- Logging MUST be privacy compliant
  ([PRIVACY.md](PRIVACY.md)).
- Secrets MUST NOT appear in audit logs.
- Unnecessary personal information MUST NOT appear in audit logs.
- Where personal data is unavoidable, it MUST be minimized and justified.

## 6. Integrity and retention

- Audit records SHOULD be tamper-evident.
- Retention MUST follow the project's retention rules.
- Audit records MUST NOT be altered or deleted to hide activity.

## 7. Prohibited practices

An agent MUST NOT:

- disable or bypass logging;
- suppress the record of an action;
- alter records to misrepresent what happened.

## 8. Relationship to other documents

- Approvals: [APPROVALS.md](APPROVALS.md).
- Data handling: [DATA_HANDLING.md](DATA_HANDLING.md).
- Incidents: [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md).
