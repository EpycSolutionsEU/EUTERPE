# Architecture Documentation

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This directory holds a project's architecture documentation. For this standard
repository, it defines how architecture MUST be documented and how Architecture
Decision Records (ADRs) are managed.

## 2. Required architecture documentation

Every project MUST document:

- The system overview: purpose, scope and context.
- The main components and their responsibilities.
- The boundaries between components and their interfaces.
- Data flows and external dependencies.
- Deployment and runtime topology where relevant.
- Known constraints, risks and non-goals.

The architecture documentation MUST stay consistent with the implementation.

## 3. Architecture Decision Records (ADRs)

### 3.1 Purpose

Significant technical decisions MUST be recorded as ADRs. An ADR captures the
context, the decision and its consequences so that future maintainers understand
**why** a choice was made.

### 3.2 Location and naming

- ADRs live in `docs/architecture/adr/`.
- Files MUST be named `NNNN-short-title.md` (for example
  `0001-use-postgresql.md`).
- Numbers MUST be sequential and MUST NOT be reused.

### 3.3 Lifecycle

| Status | Meaning |
| --- | --- |
| `Proposed` | Under discussion. |
| `Accepted` | Approved and in effect. |
| `Rejected` | Considered but not adopted. |
| `Superseded by NNNN` | Replaced by a later decision. |
| `Deprecated` | No longer relevant. |

Decisions MUST be immutable once accepted. A changed decision MUST be recorded as
a new ADR that supersedes the previous one.

### 3.4 Required content

Every ADR MUST contain: title, status, date, context, decision, alternatives
considered, and consequences. Use
[adr/0000-template.md](adr/0000-template.md).

## 4. Rules

- Architectural decisions MUST be traceable to an ADR where they are significant.
- ADRs MUST NOT be edited after acceptance; create a new ADR instead.
- Deviations from the standard MUST reference an ADR (see
  [Standard Hierarchy](../standards/standard-hierarchy.md)).
