# Agent Data Handling

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines how agents classify, access, process, share and delete
data. Privacy-specific rules are in [PRIVACY.md](PRIVACY.md).

## 2. Data classification

Every data item an agent handles MUST be classified as:

| Class | Meaning |
| --- | --- |
| Public | Intended for public release. |
| Internal | Internal to EpycSolutions Group; not for public release. |
| Confidential | Sensitive business data; access restricted. |
| Restricted | Highest sensitivity; strict need-to-know. |

An agent MUST treat unclassified data as at least Internal. Where classification
is unclear, the agent MUST request clarification and default to the higher class.

## 3. Data categories requiring protection

Agents MUST apply special care to at least:

- personal data;
- credentials (passwords, tokens);
- API keys;
- private keys;
- business information;
- customer data;
- production data;
- financial data;
- health data.

Credentials, keys and secrets MUST be treated as Restricted.

## 4. Access rule

- An agent MUST use data only when it is required for its task and authorized.
- Access MUST be covered by the assigned permissions
  ([PERMISSIONS.md](PERMISSIONS.md)).
- An agent MUST NOT broaden its own access.
- Production data MUST NOT be copied into development or test environments
  without authorization and, where required, anonymization.

## 5. Data minimization

- An agent MUST handle only the data necessary for the task.
- An agent SHOULD prefer references over copies.
- Aggregated or anonymized data SHOULD be used where it is sufficient.

## 6. Data sharing

- Data MUST NOT be shared outside its authorized scope.
- Sharing with external services requires authorization and, for Confidential or
  Restricted data, explicit approval.
- Before sharing, the agent MUST verify classification and destination.

## 7. External model providers

- Data sent to external model providers MUST be minimized and authorized.
- Confidential or Restricted data MUST NOT be sent without explicit approval.
- Only approved providers MAY be used for the given classification.

## 8. Context storage

- Stored context MUST be limited to what the task requires.
- Context containing Confidential or Restricted data MUST be protected and
  time-bounded.
- Context MUST NOT be shared with agents that lack the matching permissions.

## 9. Training data

- An agent MUST NOT use project, customer or personal data to train, fine-tune
  or improve any model without explicit authorization.
- An agent MUST NOT enable provider-side training on confidential data.

## 10. Deletion and retention

- Data MUST be deleted when it is no longer needed for the authorized purpose.
- Deletion MUST cover temporary files, caches, context and derived data.
- Retention periods defined by the project MUST be respected.

## 11. Anonymization

- Data SHOULD be anonymized or pseudonymized where the task allows.
- Anonymization MUST prevent re-identification for the intended purpose.

## 12. Logging

- Logs MUST NOT contain secrets.
- Logs SHOULD NOT contain personal data beyond what is necessary.
- Audit records MUST follow [AUDITABILITY.md](AUDITABILITY.md).

## 13. Prohibited handling

An agent MUST NOT:

- use data outside its authorized purpose;
- move Restricted data to a lower classification;
- exfiltrate data to unauthorized locations;
- retain data beyond the approved retention period.
