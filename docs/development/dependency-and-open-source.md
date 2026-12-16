# Dependency and Open Source Management

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines how dependencies and open source components are selected,
verified, maintained and governed.

## 2. Dependency selection

- Every dependency MUST be justified by a concrete need.
- The same problem MUST NOT be solved by multiple redundant libraries without
  reason.
- Dependencies SHOULD be minimized.
- The simplest sufficient dependency SHOULD be preferred.

## 3. License review

- The license of every dependency MUST be checked before adoption.
- The license MUST be compatible with the project's license and use.
- Copyleft licenses MUST NOT be introduced into a closed distribution without
  explicit approval.
- Third-party assets (fonts, icons, images) MUST be license-checked as well.

## 4. Maintenance status

- A dependency MUST be actively maintained, or the risk of using it MUST be
  documented and accepted.
- Abandoned dependencies SHOULD be replaced.
- Single-maintainer risk SHOULD be considered for critical dependencies.

## 5. Security status

- Dependencies MUST be monitored for known vulnerabilities.
- Known vulnerabilities MUST be triaged and remediated according to severity.
- Automated dependency scanning SHOULD be used where the ecosystem supports it.
- See [Security and Privacy](../security/security-and-privacy.md) for supply
  chain security.

## 6. Updates

- Dependencies MUST be updated regularly.
- Updates MUST be reviewed and tested like any other change.
- Large, risky updates SHOULD be applied incrementally.
- Lockfiles required for reproducible builds MUST be committed.

## 7. Dependency minimization

- Unused dependencies MUST be removed.
- Transitive footprints SHOULD be considered when adding a dependency.
- Heavy dependencies SHOULD be avoided where a lighter solution is sufficient.

## 8. Software Bill of Materials (SBOM)

- An SBOM SHOULD be generated for released artifacts where practical.
- The SBOM MUST reflect the actual dependency set of the release.
- SBOMs MUST be versioned with the release.

## 9. Open source compliance

- Open source licenses MUST be respected.
- Attribution requirements MUST be fulfilled.
- License texts MUST be included where required.

## 10. Third-party services

- Third-party services MUST be evaluated for security, privacy, availability and
  vendor lock-in.
- Data sent to third-party services MUST be documented and lawful (see
  [Compliance and Legal](../standards/compliance-and-legal.md)).
- Unnecessary external services MUST NOT be introduced.

## 11. Vendor lock-in

- Critical dependence on a single vendor MUST be identified and documented.
- Exit strategies SHOULD exist for critical dependencies.

## 12. Supply chain security

- Dependencies MUST be fetched from trusted, verified sources.
- Integrity verification (signatures, hashes) SHOULD be used where available.
- CI dependencies (GitHub Actions) MUST be pinned to controlled versions (see
  [CI/CD](../operations/ci-cd.md)).

## 13. License in this repository

- This repository is licensed under the EpycSolutions Group Public Source
  License, Version 1.0 (see [`LICENSE.md`](../../LICENSE.md)).
- An existing project license MUST be respected.
- This standard MUST NOT create a new `LICENSE` file or modify an existing one
  without an explicit decision.
- If no license exists, the project documentation MUST state that a license must
  be provided before publication.
