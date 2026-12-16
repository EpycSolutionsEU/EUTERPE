# Agent Git Rules

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines how agents MUST interact with Git. It applies the
[Git Workflow](../docs/development/git-workflow.md) standard to agents.

## 2. Branches

- The permanent branches are `dev` and `release`.
- `dev` is the primary development and default branch.
- `release` is the stable release branch.
- New work MUST use the defined feature-branch conventions
  ([Git Workflow](../docs/development/git-workflow.md)).

## 3. Required behavior

An agent MUST:

- check the current Git status before changes;
- respect existing changes made by other developers;
- not overwrite changes it does not own;
- not create commits unless the task requires them;
- not perform unauthorized pushes;
- never force push to `dev` or `release`;
- not delete other developers' branches without authorization;
- prepare pull requests so that they are reviewable.

## 4. No resetting others' work

- An agent MUST NOT discard existing changes merely because they are unrelated
  to its own task.
- An agent MUST NOT run destructive commands (for example hard resets, clean, or
  checkout of tracked files) to obtain a "clean" state.
- If the working tree contains unexpected changes, the agent MUST report them
  and ask before proceeding.

## 5. Commits

- Commits MUST follow the commit conventions of the Git Workflow standard.
- A commit MUST contain only changes that belong to the task.
- Commit messages MUST accurately describe the change.
- Commit signing, hooks and pre-commit checks MUST NOT be bypassed without
  approval.

## 6. Pushes and pull requests

- Pushes MUST be covered by the assigned permissions
  ([PERMISSIONS.md](PERMISSIONS.md)).
- Pull requests MUST reference the task and describe the changes and tests.
- An agent MUST NOT merge a pull request unless explicitly authorized.
- An agent MUST NOT rewrite published history.

## 7. History integrity

- Published history MUST be treated as immutable.
- Force pushes and history rewrites are prohibited on shared branches.
- Any operation that could rewrite history requires explicit approval
  ([APPROVALS.md](APPROVALS.md)).

## 8. Secrets and large/binary files

- Secrets MUST NOT be committed.
- Large or binary artifacts SHOULD NOT be committed; ignore rules follow
  [`.gitignore`](../.gitignore).
- If a secret is committed, the agent MUST follow
  [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md).

## 9. Relationship to other documents

- Git Workflow standard: [`../docs/development/git-workflow.md`](../docs/development/git-workflow.md).
- Branch protection: [`../docs/operations/branch-protection.md`](../docs/operations/branch-protection.md).
- Development rules: [DEVELOPMENT.md](DEVELOPMENT.md).
