# Documentation Standard

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines binding rules for project documentation, including the
mandatory README structure. Documentation MUST be current and consistent with
the actual implementation state.

## 2. General rules

- Documentation MUST reflect what the software actually does.
- Non-implemented features MUST NOT be described as existing.
- Documentation MUST be versioned with the code.
- Documentation MUST be written in clear, professional language.
- Code comments MUST be written in English.
- Sections that genuinely do not apply MAY be omitted with a stated reason.

## 3. Documentation categories

Every project MUST provide, as applicable:

| Category | Location | Purpose |
| --- | --- | --- |
| README | `README.md` | Entry point and orientation |
| Architecture overview | `docs/architecture/` | System structure and decisions |
| Setup and installation | `README.md`, `docs/development/` | Getting started |
| Configuration | `README.md`, `docs/` | Settings and options |
| API documentation | `docs/`, generated | Interface contracts |
| Database documentation | `docs/` | Schema, migrations, retention |
| Security documentation | `docs/security/`, `SECURITY.md` | Security model and process |
| Deployment | `docs/operations/` | How to deploy and operate |
| Operations and maintenance | `docs/operations/` | Runbooks and maintenance |
| Architecture Decision Records | `docs/architecture/adr/` | Decision history |
| Changelog | `CHANGELOG.md` | Notable changes per release |
| Developer handbook | `docs/development/` | Workflow and conventions |

## 4. README standard

Every project MUST have a `README.md` with the following sections **in this
order**. Sections that are not applicable MAY be omitted with a stated reason.

1. Project Name
2. Short description
3. Project objective
4. Development Name
5. Project status
6. Features
7. Tech stack
8. Prerequisites
9. Installation
10. Configuration
11. Development environment
12. Usage and start
13. Project structure
14. Documentation
15. Contribution
16. Contributors
17. Security
18. License
19. Support
20. Contact
21. Community

### 4.1 Formatting requirements

- Exactly one level-1 heading (the Project Name).
- Section headings MUST be level-2 (`##`), numbered consistently.
- Sub-sections MUST use level-3 (`###`).
- Heading hierarchy MUST NOT skip levels.

### 4.2 Badges

- Badges MAY be used. Only real, resolvable badges MUST be used.
- The CI status badge SHOULD be included once CI is active.
- Invented badges, version numbers or links are prohibited.

### 4.3 Content requirements

- Project status MUST state the actual maturity (for example alpha, beta,
  stable) as defined in [Release and Lifecycle](../operations/release-and-lifecycle.md).
- Version information MUST be real.
- Links MUST resolve to real targets.
- Code examples MUST be runnable or clearly marked as illustrative.
- Installation instructions MUST be complete and tested.

### 4.4 Language

- The language of the README MUST be consistent within the file.
- The chosen language MUST be recorded in the project's standard deviation
  record if it differs from the group default.

### 4.5 Currency

- README content MUST be updated when behavior changes.
- A README that contradicts the implementation is a defect.

### 4.6 Support, contact and community

- The Support, Contact and Community sections MUST contain the central
  EpycSolutions Group standard values (see [SUPPORT.md](../../SUPPORT.md)).
- These values MUST NOT be replaced with invented, project-specific addresses
  during initialization.
- Project-specific support or contact options MAY be added only when they are
  explicitly provided by the project owner, and only in addition to the group
  values.

## 5. Architecture Decision Records

Architectural decisions MUST be recorded as ADRs. See
[Architecture](../architecture/README.md).

## 6. Changelogs

Changelogs MUST follow the structure in
[CHANGELOG.md](../../CHANGELOG.md) and
[Release and Lifecycle](../operations/release-and-lifecycle.md).

## 7. Review

Documentation changes MUST be reviewed like code changes. Documentation MUST be
part of the definition of done.
