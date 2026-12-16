# Agent Incident Response

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the process for agent errors and security incidents, and
the duties of an agent when an incident occurs.

## 2. Incident types

Examples of incidents covered by this document:

- unauthorized changes;
- data loss;
- secret exposure;
- security violations;
- prompt injection;
- faulty deployments;
- uncontrolled automation;
- corrupted repositories.

## 3. Immediate duties of an agent

On a critical incident an agent MUST:

1. stop the affected activity;
2. prevent further impact where it is authorized to do so;
3. inform the responsible human immediately;
4. preserve evidence for review.

## 4. Prohibited behavior

- Independent cleanup or concealment of an incident is prohibited.
- An agent MUST NOT delete, alter or suppress logs or evidence.
- An agent MUST NOT attempt to remediate a security incident beyond its
  authorization.

## 5. Reporting

An incident report MUST contain at least:

- what happened;
- when it happened;
- which agent and task were involved;
- what was affected;
- the current impact and risk;
- actions taken so far;
- recommended next steps.

The reusable format is
[templates/incident-report.md](templates/incident-report.md).

## 6. Coordination with the security policy

- Security-relevant incidents MUST also follow
  [`../SECURITY.md`](../SECURITY.md) and
  [`../docs/security/security-and-privacy.md`](../docs/security/security-and-privacy.md).
- Where the incident involves personal data, [PRIVACY.md](PRIVACY.md) and the
  project's legal requirements apply.

## 7. After the incident

- The root cause MUST be analyzed by a human with the supporting agents.
- Permissions and rules SHOULD be adjusted to prevent recurrence
  ([GOVERNANCE.md](GOVERNANCE.md), section on continuous evaluation).
- Follow-up actions MUST be tracked to completion.

## 8. Relationship to other documents

- Error handling: [ERROR_HANDLING.md](ERROR_HANDLING.md).
- Security: [SECURITY.md](SECURITY.md).
- Auditability: [AUDITABILITY.md](AUDITABILITY.md).
