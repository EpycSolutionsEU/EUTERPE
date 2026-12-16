# DevOps and Infrastructure

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects with deployable components
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines requirements for environments, builds, deployment,
configuration, monitoring and resilience. The infrastructure remains technology
open (see [Technology Openness](../standards/technology-openness.md)).

## 2. Development environments

- Environments MUST be reproducible.
- Environment setup SHOULD be defined as code.
- Local, staging and production environments MUST be separated.
- Differences between environments MUST be explicit and documented.

## 3. Build processes

- Builds MUST be reproducible (see
  [Engineering Constitution](../standards/engineering-constitution.md)).
- Build steps MUST be automated and documented.
- Build artifacts MUST be versioned and traceable to a source revision.

## 4. CI/CD

Continuous integration and delivery MUST follow [CI/CD](ci-cd.md).

## 5. Containerization

- Where containers are used, images MUST be minimal and reproducible.
- Images MUST be built from trusted base images with pinned versions.
- Containers MUST NOT run as root unless required and justified.
- Secrets MUST NOT be baked into images.

## 6. Deployment

- Deployments MUST be automated where practical.
- Deployments MUST be traceable to a specific version.
- Production deployments MUST NOT be automatic without explicit project
  configuration and approval.
- Rollback capability MUST exist for every deployment.

## 7. Environment separation

- Production data MUST NOT be used in non-production environments.
- Non-production environments MUST NOT have uncontrolled access to production
  systems.
- Access to each environment MUST be controlled.

## 8. Secrets

- Secrets MUST be managed through a dedicated mechanism (for example GitHub
  Secrets or a secret manager).
- Secrets MUST NOT be stored in the repository or in images.
- Secrets MUST be rotatable.
- Secret access MUST be least-privilege.

## 9. Configuration

- Configuration MUST be externalized from code.
- Configuration MUST be documented.
- Environment-specific values MUST NOT be hard coded.
- Configuration MUST be validated at startup.

## 10. Monitoring and observability

- Systems MUST expose the signals needed to detect failures (logs, metrics,
  traces) where applicable.
- Monitoring MUST cover availability, errors and performance.
- Observability data MUST NOT contain secrets or unnecessary personal data.

## 11. Logging

- Logging MUST follow
  [Architecture and Engineering](../standards/architecture-and-engineering.md).
- Logs MUST be centralized where multiple components are involved.
- Log retention MUST be defined and privacy-compliant.

## 12. Alerting

- Alerts MUST be actionable.
- Alert thresholds MUST be defined and reviewed.
- Where alerts are used, they MUST have a named owner.

## 13. Health checks

- Services SHOULD expose health and readiness checks.
- Health checks MUST NOT require authentication where the platform requires
  open access, and MUST NOT expose sensitive information.

## 14. Backups

Backups MUST follow
[Database and Data Management](../standards/database-and-data-management.md).
Backup frequency and retention MUST be documented.

## 15. Disaster recovery

- A disaster recovery plan MUST exist for critical systems.
- Recovery objectives (RTO, RPO) SHOULD be defined.
- Recovery procedures MUST be tested.

## 16. Rollbacks

- Every deployment MUST have a rollback path.
- Rollbacks MUST be tested.
- Data-affecting changes MUST have a migration and rollback plan.

## 17. Scaling

- Scaling strategy MUST be documented for systems with variable load.
- Scaling assumptions and limits MUST be known.
- Automatic scaling, where used, MUST be bounded and monitored.
