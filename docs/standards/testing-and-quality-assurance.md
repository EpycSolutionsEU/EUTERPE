# Testing and Quality Assurance

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines binding quality requirements and meaningful minimum
expectations per project type. It deliberately avoids blanket coverage quotas
that do not represent a meaningful quality proof.

## 2. General rules

- Tests MUST be deterministic and reproducible.
- Tests MUST be runnable in CI.
- Failing tests MUST block a merge.
- Tests MUST NOT depend on production data or external systems that cannot be
  controlled.
- Test code MUST be maintained with the same care as production code.

## 3. Test levels

### 3.1 Unit tests

Verify a single unit of behavior in isolation. SHOULD be fast and free of I/O.

### 3.2 Integration tests

Verify the interaction of multiple components, including real dependencies where
practical (database, queue, filesystem).

### 3.3 End-to-end tests

Verify a complete user or system flow across the real stack. SHOULD focus on the
most critical journeys.

### 3.4 API tests

Verify contracts of exposed interfaces: status codes, schemas, errors,
authentication and authorization.

### 3.5 Security tests

Verify that security controls work: authentication, authorization, input
validation, injection resistance, rate limiting. The scope follows
[Security and Privacy](../security/security-and-privacy.md).

### 3.6 Regression tests

Every fixed defect MUST be covered by a test that would have caught it.

### 3.7 Performance tests

Required where performance is a defined requirement. MUST measure against the
documented target.

## 4. Test data

- Test data MUST NOT contain real personal data.
- Test data MUST be generated, anonymized or synthetic.
- Fixtures MUST be versioned and reproducible.
- Seeds and factories SHOULD be used to create consistent data.

## 5. Test environments

- Tests MUST run in isolated, reproducible environments.
- The environment MUST be defined as code where practical.
- Production credentials MUST NOT be used in test environments.

## 6. CI quality checks

- Linting, formatting checks, type checking (where applicable) and tests MUST run
  in CI.
- CI MUST fail on quality violations.
- The set of checks MUST be documented (see
  [CI/CD](../operations/ci-cd.md)).

## 7. Code reviews

Code reviews complement automated tests. They MUST verify correctness,
security, privacy, accessibility, tests, documentation and maintainability. See
[CONTRIBUTING.md](../../CONTRIBUTING.md).

## 8. Minimum expectations per project type

| Project type | Unit | Integration | E2E | API | Security | Performance |
| --- | --- | --- | --- | --- | --- | --- |
| Library | MUST | SHOULD | N/A | N/A | SHOULD | SHOULD |
| Backend service / API | MUST | MUST | SHOULD | MUST | MUST | SHOULD |
| Web application | MUST | MUST | MUST | SHOULD | MUST | SHOULD |
| Desktop application | MUST | SHOULD | SHOULD | N/A | MUST | SHOULD |
| Mobile application | MUST | SHOULD | SHOULD | N/A | MUST | SHOULD |
| Infrastructure project | MUST | MUST | N/A | N/A | MUST | SHOULD |

`N/A` requires a one-line justification in the project documentation.

## 9. Coverage

- Coverage is a means, not a goal.
- A fixed, blanket coverage percentage MUST NOT be mandated.
- Where coverage is used, it MUST be defined per module based on risk, and MUST
  be justified.
- Critical security and data paths MUST be covered regardless of overall
  coverage.
