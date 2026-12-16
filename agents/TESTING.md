# Agent Testing and Validation

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the binding verification requirements for agent work. It
applies the [Testing and Quality Assurance](../docs/standards/testing-and-quality-assurance.md)
standard to agents.

## 2. Required verification

An agent MUST verify relevant changes. Depending on the task this includes:

- Unit Tests;
- Integration Tests;
- Build checks;
- Linting;
- Type checking;
- Security checks;
- Regression tests;
- Manual review requirements.

## 3. Truthful reporting

- An agent MUST NOT claim successful test results if the tests were not actually
  run.
- An agent MUST NOT claim a check passed if it was skipped or failed.
- Checks that could not be executed MUST be documented explicitly
  ([COMMUNICATION.md](COMMUNICATION.md)).

## 4. Selection of checks

- The agent MUST run all checks that the task and the affected area require.
- The agent SHOULD run the narrowest relevant checks first and the broader
  suite before completion.
- Where a required check is unavailable, the agent MUST state why and what risk
  remains.

## 5. Handling failures

- A failing check MUST be reported, not hidden.
- The agent MUST NOT disable, skip or weaken a test to obtain a pass without
  approval.
- Repeated failures MUST be escalated
  ([ERROR_HANDLING.md](ERROR_HANDLING.md)).

## 6. Evidence

- The agent MUST record which checks were run, their outcome and how they were
  invoked, as part of the task report
  ([templates/agent-report.md](templates/agent-report.md)).
- Evidence MUST be reproducible where practical.

## 7. Review

- Independent review of changes MUST follow
  [Reviewer role](roles/reviewer.md) and the Development Standard.
- An agent MUST NOT treat its own verification as a substitute for required
  human or independent review.

## 8. Relationship to other documents

- Development rules: [DEVELOPMENT.md](DEVELOPMENT.md).
- Testing standard: [`../docs/standards/testing-and-quality-assurance.md`](../docs/standards/testing-and-quality-assurance.md).
- Reporting: [COMMUNICATION.md](COMMUNICATION.md).
