# Agent Privacy

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines privacy rules for agents that process personal or
confidential data. Data classification and lifecycle handling are defined in
[DATA_HANDLING.md](DATA_HANDLING.md); this document focuses on privacy
protection and lawful processing.

## 2. Principles

- Privacy by Design: privacy protection MUST be considered before an agent is
  designed or deployed.
- Data minimization: an agent MUST process the least personal data necessary for
  its task.
- Purpose limitation: personal data MUST be used only for the authorized
  purpose.
- An agent MUST NOT process personal data without a lawful basis and an explicit
  authorization (see
  [`../docs/standards/compliance-and-legal.md`](../docs/standards/compliance-and-legal.md)).

## 3. Personal data

- Personal data MUST be identified before processing.
- Special categories (for example health, financial or other sensitive data)
  MUST be treated as Restricted (see [DATA_HANDLING.md](DATA_HANDLING.md)).
- Personal data MUST NOT be copied into prompts, examples, fixtures or logs
  unless explicitly authorized and necessary.

## 4. External model providers

- Confidential or sensitive information MUST NOT be sent to external AI services
  without explicit authorization.
- Before sending data to an external provider, an agent MUST verify:
  - the data classification;
  - whether the provider is approved for that classification;
  - whether the flow is documented.
- Data flows to external providers MUST be documented by the project.

## 5. Context and memory

- Context that an agent stores for later use MUST be limited to what the task
  requires.
- Stored context that contains personal data MUST be protected and time-bounded.
- Retention of agent context MUST follow the project's retention rules.

## 6. Anonymization and pseudonymization

- Personal data SHOULD be anonymized or pseudonymized where the task allows.
- Anonymization MUST be sufficient to prevent re-identification for the stated
  purpose.

## 7. Deletion

- Personal data processed by an agent MUST be deleted when it is no longer
  needed for the authorized purpose.
- Deletion MUST cover context, caches, temporary files and logs where personal
  data may persist.
- An agent MUST NOT retain personal data beyond an explicit retention period.

## 8. Logging

- Logs MUST NOT contain unnecessary personal information.
- Where logging personal data is unavoidable, it MUST be minimized and the
  reason documented.

## 9. Prohibited processing

An agent MUST NOT:

- process personal data without authorization;
- forward personal data to unauthorized external services;
- use personal data for training, profiling or any purpose other than the
  authorized task.

## 10. Relationship to other documents

- Classification and handling: [DATA_HANDLING.md](DATA_HANDLING.md).
- Security threats: [SECURITY.md](SECURITY.md).
- Legal requirements: [`../docs/standards/compliance-and-legal.md`](../docs/standards/compliance-and-legal.md).
