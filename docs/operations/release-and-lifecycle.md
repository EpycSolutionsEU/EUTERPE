# Release and Lifecycle

> **Status:** Binding
> **Scope:** All EpycSolutions Group products and projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines maturity stages, versioning, release criteria and
end-of-life rules.

## 2. Maturity stages

| Stage | Meaning |
| --- | --- |
| **Alpha** | Early development. Unstable, breaking changes expected, not for production. |
| **Beta** | Feature complete for the intended scope. API mostly stable, not recommended for production without review. |
| **Stable** | Production ready. Backward compatibility expected within a major version. |

The current stage MUST be stated in the project `README.md`.

## 3. Semantic versioning

- Versions MUST follow [Semantic Versioning](https://semver.org/) (`MAJOR.MINOR.PATCH`).
- `MAJOR` - incompatible changes.
- `MINOR` - backward-compatible functionality.
- `PATCH` - backward-compatible fixes.
- Pre-releases MUST use identifiers (for example `1.0.0-beta.1`).
- Tags MUST use the `v` prefix (for example `v1.4.0`).

## 4. Release criteria

A release MUST NOT be published unless:

- All required quality gates pass (tests, reviews, CI) - see
  [Testing and Quality Assurance](../standards/testing-and-quality-assurance.md).
- The documentation is current and consistent.
- `CHANGELOG.md` is updated.
- Breaking changes include a migration path.
- Security-relevant changes are reviewed.

## 5. Update strategies

- Update strategies MUST be documented per project.
- Updates MUST NOT silently change behavior for the user without notice.
- Security updates MUST be delivered with priority (see
  [SECURITY.md](../../SECURITY.md)).

## 6. Migrations

- Breaking changes MUST provide a documented migration path.
- Data migrations MUST follow
  [Database and Data Management](../standards/database-and-data-management.md).
- Migration steps MUST be tested before release.

## 7. Deprecation

- Deprecated functionality MUST be marked and MUST name the replacement.
- Deprecation MUST state the removal timeline.
- A deprecation period SHOULD span at least one minor release.

## 8. End of life

- An end-of-life (EOL) date MUST be announced for major versions.
- After EOL, no security or bug fixes MUST be expected.
- The support window MUST be documented per project (see
  [SECURITY.md](../../SECURITY.md)).

## 9. Support periods

- Support periods MUST be defined per project and stated in the README and
  `SECURITY.md`.
- Long-term support, where offered, MUST be documented explicitly.

## 10. Security updates

- Security fixes MUST be prioritized and may be released outside the regular
  cycle.
- Details MUST NOT be disclosed before a fix is available.

## 11. Release notes

- Release notes MUST summarize notable changes.
- Release notes MUST reference the changelog.
- Release notes MUST NOT claim features that are not implemented.
