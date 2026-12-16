# API and Integration

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects exposing or consuming interfaces
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines requirements for APIs and integrations. Not every
communication form must be used in every project. A project MUST document which
forms it uses and why.

## 2. Communication forms

- **REST** - conventional for request/response resource APIs.
- **WebSockets** (or equivalent) - for real-time, bidirectional communication.
- **RPC** - for explicit remote procedure calls where REST is a poor fit.

The chosen form MUST be documented as an Architecture Decision Record (see
[Architecture](../architecture/README.md)).

## 3. API versioning

- Every public API MUST be versioned.
- Versioning strategy MUST be documented and applied consistently.
- Backward-compatible changes SHOULD be made within a version.
- Breaking changes MUST introduce a new version and follow the deprecation
  process in [Release and Lifecycle](../operations/release-and-lifecycle.md).

## 4. Request and response schemas

- Requests and responses MUST follow defined schemas.
- Schemas MUST be documented and MUST be validated on input.
- Undocumented or implicit fields MUST NOT be accepted silently.
- Responses MUST be consistent and MUST use stable field names.

## 5. Error structures

- Errors MUST use a consistent, documented structure.
- Error responses MUST include a stable machine-readable code and a safe,
  human-readable message.
- Internal details, stack traces and sensitive data MUST NOT be exposed.

## 6. Authentication

- All non-public endpoints MUST require authentication.
- Authentication mechanisms MUST follow
  [Security and Privacy](../security/security-and-privacy.md).

## 7. Authorization

- Access MUST be enforced per resource and per action.
- Authorization MUST NOT rely on the client to hide unauthorized functionality.

## 8. Pagination

- Collection endpoints MUST support pagination.
- The pagination strategy (offset or cursor) MUST be documented.
- Unbounded result sets MUST NOT be returned.

## 9. Rate limiting

- Public APIs SHOULD enforce rate limiting.
- Limits MUST be documented.
- Exceeding a limit MUST return a clear error and an appropriate status code.

## 10. Idempotency

- Operations that may be retried MUST be idempotent or MUST support idempotency
  keys.
- Non-idempotent operations MUST be documented as such.

## 11. Webhooks

- Outgoing webhooks MUST be authenticated or signed.
- Webhook consumers MUST verify signatures and MUST treat payloads as untrusted.
- Webhook delivery MUST define retry behavior.

## 12. Documentation

- Every public API MUST be documented.
- Documentation MUST describe endpoints, parameters, schemas, errors and
  authentication.
- Documentation MUST be kept consistent with the implementation.

## 13. Deprecation

- Deprecated endpoints MUST be marked and MUST state the replacement and the
  removal timeline.
- Deprecation MUST follow
  [Release and Lifecycle](../operations/release-and-lifecycle.md).

## 14. Backward compatibility

- Public interfaces SHOULD remain backward compatible within a major version.
- Removing or renaming fields, changing types or tightening validation are
  breaking changes and MUST be handled as such.
