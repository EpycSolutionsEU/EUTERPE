# Security and Privacy

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines binding security and privacy requirements. It supports the
principles Security by Design, Privacy by Design and Secure by Default from the
[Engineering Constitution](../standards/engineering-constitution.md).

## 2. Cryptography

- Cryptographic primitives MUST NOT be invented or implemented from scratch.
- Only established, reviewed cryptographic libraries and algorithms MUST be used.
- Keys and secrets MUST be handled through established mechanisms, never in code.

## 3. Authentication

- All non-public surfaces MUST require authentication.
- Authentication mechanisms MUST use established, reviewed implementations.
- Credentials MUST be stored using a strong, salted password hash where
  applicable.
- Multi-factor authentication SHOULD be supported where the risk justifies it.

## 4. Authorization

- Authorization MUST enforce least privilege.
- Access MUST be checked on the server side for every protected action.
- Client-side checks MUST NOT be relied upon for enforcement.

## 5. RBAC and permission systems

- Roles and permissions MUST be modeled explicitly.
- Permissions MUST map to concrete actions on concrete resources.
- Permission changes MUST be auditable.

## 6. Session management

- Sessions MUST expire.
- Sessions MUST be invalidated on logout and on privilege change.
- Session identifiers MUST be unpredictable and protected.

## 7. Token management

- Tokens MUST have a defined lifetime and scope.
- Tokens MUST be revocable or short-lived.
- Tokens MUST NOT be logged or stored insecurely.
- Refresh mechanisms, where used, MUST follow established patterns (for example
  rotation).

## 8. Encryption

- Data in transit MUST be encrypted using current protocols (for example TLS).
- Data at rest MUST be encrypted where it is sensitive.
- Obsolete protocols and ciphers MUST NOT be used.

## 9. Secrets management

- Secrets MUST NOT be committed to the repository.
- Secrets MUST be managed through a dedicated mechanism (see
  [DevOps and Infrastructure](../operations/devops-and-infrastructure.md)).
- Secrets MUST be rotatable and least-privilege.

## 10. Input validation and output encoding

- All external input MUST be validated at the trust boundary.
- Output MUST be encoded for its destination context (HTML, SQL, shell, etc.).
- Allow-listing SHOULD be preferred over block-listing.

## 11. Injection

- SQL injection MUST be prevented using parameterized queries
  (see [Database and Data Management](../standards/database-and-data-management.md)).
- Command, OS and template injection MUST be prevented by avoiding untrusted input
  in interpreters.
- XSS MUST be prevented by contextual output encoding and a Content Security
  Policy where applicable.
- CSRF MUST be prevented for state-changing requests using established
  protections (for example anti-CSRF tokens or same-site cookies).

## 12. Rate limiting and abuse prevention

- Public endpoints SHOULD enforce rate limiting.
- Abuse patterns (brute force, enumeration, scraping) MUST be considered.
- Limits MUST be documented (see
  [API and Integration](../standards/api-and-integration.md)).

## 13. Audit logging

- Security-relevant events MUST be logged (authentication, authorization
  changes, data exports, admin actions).
- Audit logs MUST be protected against tampering.
- Audit logs MUST NOT contain secrets.

## 14. Secure updates

- Update mechanisms MUST verify integrity and authenticity.
- Update channels MUST be protected.
- See [Release and Lifecycle](../operations/release-and-lifecycle.md).

## 15. Supply chain security

- Dependencies MUST be fetched from trusted sources.
- See
  [Dependency and Open Source Management](../development/dependency-and-open-source.md).

## 16. Backup and recovery

Backups MUST follow
[Database and Data Management](../standards/database-and-data-management.md) and
[DevOps and Infrastructure](../operations/devops-and-infrastructure.md).

## 17. Privacy requirements

### 17.1 Data minimization

- Only the personal data that is necessary MUST be collected and processed.
- Data collection MUST have a documented purpose.

### 17.2 Data deletion

- Deletion requests MUST be implementable end to end.
- Deletion MUST cover all relevant storage locations.

### 17.3 Retention periods

- Retention periods MUST be defined and enforced.
- Data MUST NOT be kept longer than necessary.

## 18. Threat modeling

- Systems MUST undergo threat modeling as part of design.
- Identified threats MUST be mitigated or explicitly accepted and documented.

## 19. Confidentiality of sensitive information

- Sensitive information MUST NOT unintentionally end up in logs, repositories or
  public issue systems.
- See [Architecture and Engineering](../standards/architecture-and-engineering.md#10-logging).
