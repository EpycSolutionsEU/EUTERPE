# Database and Data Management

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects that persist data
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines requirements for data modeling, schema management,
integrity, access and data protection. Database technologies remain project
specific (see [Technology Openness](technology-openness.md)).

## 2. Data modeling

- The data model MUST be documented before significant implementation.
- Entities, relationships and constraints MUST be explicit.
- The model MUST reflect the real domain and MUST avoid accidental duplication.
- Sensitive data MUST be identified in the model.

## 3. Schema versioning

- The schema MUST be versioned.
- The current schema version MUST be identifiable at any time.
- Schema changes MUST be traceable to a change in the repository.

## 4. Migrations

- Every schema change MUST be applied through a migration.
- Migrations MUST be versioned, ordered and idempotent where practical.
- Migrations MUST be tested against a representative dataset.
- Destructive migrations MUST be reviewed and MUST have a backup and rollback
  plan.

## 5. Rollbacks

- A rollback path MUST exist for every migration that changes or removes data.
- Rollbacks MUST be tested, not assumed.
- Irreversible migrations MUST be clearly documented as such and require
  approval.

## 6. Transactions

- Operations that must be atomic MUST run in a transaction.
- Transaction boundaries MUST be explicit.
- Long-running or interactive transactions SHOULD be avoided.

## 7. Data integrity and constraints

- Integrity MUST be enforced at the database level where possible (keys, unique
  constraints, foreign keys, checks).
- Application-level validation MUST NOT be the only protection for integrity.
- Nullability and defaults MUST be explicit and intentional.

## 8. Indexing

- Indexes MUST support the actual query patterns.
- Indexes MUST be reviewed when query patterns change.
- Unused or redundant indexes SHOULD be removed.

## 9. Database access

- Database access MUST be centralized behind a defined layer.
- Ad hoc queries scattered through business logic MUST be avoided.
- Queries MUST be parameterized. String concatenation of user input into queries
  is prohibited (see [Security and Privacy](../security/security-and-privacy.md)).

## 10. Multi-tenancy

- Where required, multi-tenancy MUST be implemented with an explicit isolation
  strategy.
- Tenant isolation MUST be enforced at a level that does not depend on correct
  application code alone.
- Cross-tenant access MUST be prevented and tested.

## 11. Soft and hard deletes

- The choice between soft and hard deletes MUST be explicit per entity.
- Soft deletes MUST define what "deleted" means for queries, uniqueness and
  retention.
- Hard deletes MUST be irreversible and MUST follow the retention and deletion
  rules in section 13.

## 12. Backup and restore

- Backups MUST be automated and their frequency documented.
- Restores MUST be tested regularly, not only assumed.
- Backup retention MUST be defined.
- Backups MUST be protected against unauthorized access and MUST be encrypted.

## 13. Privacy-compliant storage

- Personal data MUST be minimized and stored only as long as necessary.
- Retention periods MUST be defined and enforced.
- Deletion requests MUST be implementable end to end.
- Storage of personal data MUST comply with
  [Security and Privacy](../security/security-and-privacy.md) and
  [Compliance and Legal](compliance-and-legal.md).
