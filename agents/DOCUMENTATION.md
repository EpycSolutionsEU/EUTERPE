# Agent Documentation Rules

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines how agents create and update documentation. It applies the
[Documentation Standard](../docs/standards/documentation-standard.md) to agents.

## 2. When to update documentation

An agent MUST update documentation when a change affects:

- public behavior;
- configuration or setup;
- interfaces or data models;
- operational procedures;
- anything a reader needs to use or maintain the change.

## 3. Accuracy

- Documentation MUST reflect the actual state of the code and configuration.
- An agent MUST NOT document behavior it has not verified.
- Unknown or unverified details MUST be marked as such.

## 4. Consistency

- Documentation MUST follow the existing structure, tone and conventions.
- Documentation SHOULD reuse existing terminology and cross-references.
- An agent MUST NOT restructure documentation outside the task scope.

## 5. Changelog and records

- Notable changes MUST be recorded in
  [`../CHANGELOG.md`](../CHANGELOG.md) by the responsible human or per project
  rules.
- Architecture-affecting decisions MUST be recorded as ADRs
  ([Architecture](../docs/architecture/README.md)).

## 6. Placeholders

- Documentation MUST NOT contain invented facts, versions, names or contacts.
- Missing real data MUST remain a clearly marked placeholder
  ([Project Initialization](../docs/development/project-initialization.md)).

## 7. Relationship to other documents

- Documentation standard: [`../docs/standards/documentation-standard.md`](../docs/standards/documentation-standard.md).
- Communication and reporting: [COMMUNICATION.md](COMMUNICATION.md).
- Development rules: [DEVELOPMENT.md](DEVELOPMENT.md).
