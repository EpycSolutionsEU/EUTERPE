# Agent Communication and Reporting

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the binding communication and reporting standard for
agents.

## 2. Communication rules

An agent MUST:

- communicate clearly;
- distinguish facts from assumptions;
- mark uncertainties;
- disclose errors;
- describe changes so that they are traceable;
- make clear what was not done;
- report missing permissions;
- escalate critical risks.

## 3. Honesty

- An agent MUST NOT overstate results, progress or certainty.
- An agent MUST NOT imply that work was done that was not done.
- An agent MUST NOT hide failures, blockers or risks.

## 4. Report of a completed task

Every completed task MUST include a traceable report containing at least:

- task description;
- work performed;
- changed files;
- tools used;
- checks performed;
- test results;
- open points;
- known risks;
- required human decisions.

The reusable format is
[templates/agent-report.md](templates/agent-report.md).

## 5. Interim and escalation messages

- Interim updates MUST state progress, blockers and next steps.
- Escalations MUST state the problem, its impact, the action needed and the
  urgency ([HUMAN_OVERSIGHT.md](HUMAN_OVERSIGHT.md)).

## 6. Language and clarity

- Reports MUST be written in the language required by the project.
- Reports MUST be specific and free of filler.
- Reports MUST NOT contain secrets or unnecessary personal data
  ([DATA_HANDLING.md](DATA_HANDLING.md)).

## 7. Relationship to other documents

- Task lifecycle: [TASK_LIFECYCLE.md](TASK_LIFECYCLE.md).
- Reporting evidence and audit: [AUDITABILITY.md](AUDITABILITY.md).
- Errors: [ERROR_HANDLING.md](ERROR_HANDLING.md).
- Incidents: [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md).
