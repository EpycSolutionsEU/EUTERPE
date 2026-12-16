# Standard Hierarchy

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This document defines the hierarchy of standards, their binding force and the
mandatory process for justified deviations.

## 2. Hierarchy levels

| Level | Name | Description |
| --- | --- | --- |
| 1 | **EpycSolutions Group Standard** | The Engineering Constitution and the bindings it declares. The supreme instance. |
| 2 | **Engineering Standards** | The standards under `docs/standards/`, `docs/security/`, `docs/operations/` and `docs/development/` in this repository. |
| 3 | **Product Standards** | Rules that apply to one product or product family. |
| 4 | **Project-Specific Standards** | Rules that apply to a single repository or project. |

## 3. Rules

- The Group Standard (level 1) is the highest authority.
- Lower levels MUST NOT silently weaken a higher level.
- Lower levels MAY add stricter or more specific requirements.
- A conflict MUST be resolved in favour of the higher level.
- Projects MAY define additional requirements provided they do not weaken any
  higher-level requirement.

## 4. Deviations

Every deviation from a higher-level requirement MUST be documented and approved.
A deviation record MUST contain:

| Field | Description |
| --- | --- |
| Requirement | The exact requirement that is not fully met. |
| Justification | Why the deviation is necessary. |
| Responsible party | The named owner accountable for the deviation. |
| Scope | The affected products, components or repositories. |
| Risk assessment | The risks introduced and how they are mitigated. |
| Expiry date | Optional. The date by which the deviation must be reviewed or removed. |
| Approval | Who approved the deviation and when. |

Deviations SHOULD be recorded as an Architecture Decision Record (see
[Architecture](../architecture/README.md)) and MUST be reviewable.

## 5. Precedence examples

- A project `SECURITY.md` MAY add stricter rules but MUST NOT weaken
  [SECURITY.md](../../SECURITY.md) at the root.
- A project rule that permits direct commits to `release` is invalid because it
  contradicts the [Git workflow](../development/git-workflow.md).
- A project MAY require 100% test coverage for a safety-critical module even
  though the standard does not mandate a fixed coverage number.
