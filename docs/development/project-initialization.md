# Project Initialization

> **Status:** Binding
> **Scope:** Bootstrapping of new EpycSolutions Group repositories
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This document is the authoritative instruction for initializing a new project
with the EpycSolutions Group Development Standard. It is written so that both human
developers and AI-assisted tools such as Trae can execute it.

## 2. Required inputs (exactly two)

Initialization MUST begin with exactly two inputs and MUST NOT ask any further
initialization questions:

1. **Development Name** - the responsible development area or organizational
   unit.
2. **Project Name** - the concrete product or project name.

If either input is missing, it MUST be requested. No other questions are asked
before initialization.

## 3. Preconditions

- If the repository already contains content, it MUST be analyzed first.
- Existing implementations, configurations and Git history MUST be preserved.
- Existing licenses MUST be respected.
- No invented version numbers, release states, contributors, contact details or
  feature descriptions MAY be used.

## 4. Initialization steps

Trae (or the responsible developer) MUST perform the following steps in order:

1. Ask for exactly `Development Name` and `Project Name`.
2. Analyze the repository and the existing Git structure.
3. Detect existing files and configurations.
4. Identify the technology stack.
5. Respect the existing license (do not create or modify a `LICENSE` without an
   explicit decision).
6. Initialize the repository foundation structure.
7. Create or extend `README.md` following the
   [Documentation Standard](../standards/documentation-standard.md).
8. Create or extend `.gitignore` for the detected stack.
9. Create `.editorconfig`.
10. Create or check `.gitattributes`.
11. Create `CONTRIBUTORS.md`.
12. Create `CONTRIBUTING.md`.
13. Create `CODE_OF_CONDUCT.md`.
14. Create `SECURITY.md`.
15. Create `SUPPORT.md` with the central EpycSolutions Group support, contact
    and community channels.
16. Initialize `CHANGELOG.md`.
17. Create the GitHub Issue Forms.
18. Create the pull request template.
19. Create the CI workflows.
20. Provide the engineering and project documentation.
21. Provide the agent governance structure: create `AGENTS.md` and the `agents/`
    directory (rules, templates and roles) so that agent rules are available
    automatically (see the [Agent Governance Standard](../../AGENTS.md)).
22. Verify all created files for consistency.

## 5. Preservation rules

- Existing working configurations MUST be preserved.
- Source code files, product features and existing Git history MUST NOT be
  changed without an explicit instruction.
- Existing files MUST be extended rather than overwritten where content exists.
- Placeholders that require real data MUST remain clearly marked as placeholders.
- The central EpycSolutions Group contact values
  (`support@epycsolutions-group.eu`, `contact@epycsolutions-group.eu` and the
  official Discord invite) MUST be kept unchanged. They MUST NOT be replaced
  with invented, project-specific addresses.
- Project-specific support or contact options MAY be added only when they are
  explicitly provided by the project owner, and only in addition to the group
  values.

## 6. Behavior with an empty repository

- A fully empty repository MUST result in a complete, valid foundation.
- CI MUST be executable even without a detected stack.
- Stack-specific jobs MUST remain disabled until a stack is detected
  (see [CI/CD](../operations/ci-cd.md)).

## 7. Behavior with an existing repository

- Detect and keep the existing stack, tooling and configuration.
- Add only missing foundation files.
- Flag conflicting rules (for example an existing `.gitignore` that ignores
  required files) for correction.
- Never delete required files.

## 8. Output

Initialization MUST end with:

- A complete repository foundation as defined in
  [Repository Foundation](../standards/repository-foundation.md).
- A note listing all created files and any open placeholders that require real
  data (for example contact addresses).
