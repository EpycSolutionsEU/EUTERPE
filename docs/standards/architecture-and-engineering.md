# Architecture and Engineering

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines binding technical requirements for architecture and
engineering across all EpycSolutions Group projects. All rules are subject to the
[Engineering Constitution](engineering-constitution.md).

## 2. System architecture

- Every system MUST have a documented architecture overview before it is built.
- The architecture MUST state responsibilities, boundaries, data flows and
  external dependencies.
- Architectural decisions MUST be recorded as Architecture Decision Records
  (see [Architecture](../architecture/README.md)).
- The architecture MUST be revisable: it MUST be possible to change a component
  without rewriting the whole system.

## 3. Modularization and separation of concerns

- Systems MUST be decomposed into modules with a single, well-defined
  responsibility.
- Modules MUST have explicit boundaries and interfaces.
- A module MUST NOT reach into the internals of another module.
- Dependencies MUST flow in one direction where practical. Cyclic dependencies
  between modules MUST be avoided.

## 4. Clean code

- Code MUST be readable without additional explanation.
- Names MUST be intention-revealing and consistent.
- Functions and methods SHOULD have a single responsibility.
- Comments MUST explain *why*, not *what*. Comments MUST be written in English.
- Dead code, commented-out code and unused exports MUST be removed, not kept.

## 5. SOLID and design principles

- SOLID principles SHOULD be applied where they reduce coupling and improve
  clarity.
- SOLID MUST NOT be applied dogmatically. Unjustified abstraction violates
  [Minimal Complexity](engineering-constitution.md#311-minimal-complexity).
- Composition SHOULD be preferred over deep inheritance.

## 6. Naming conventions

- Identifiers MUST be descriptive and unambiguous.
- Abbreviations MUST be avoided unless they are widely understood.
- Naming MUST follow the conventions of the chosen language and be applied
  consistently within a project.
- Booleans MUST read as assertions (for example `isEnabled`, `hasAccess`).

## 7. Dependency injection

- Dependency injection SHOULD be used where it improves testability and reduces
  coupling.
- Global mutable state SHOULD be avoided.
- Where DI adds no value, it MUST NOT be introduced purely for its own sake.

## 8. Dependency management

- Dependencies MUST be intentional and justified.
- Transitive dependencies MUST be considered part of the supply chain (see
  [Dependency and Open Source Management](../development/dependency-and-open-source.md)).
- Dependencies MUST be pinned or locked where reproducibility requires it.
- Unused dependencies MUST be removed.

## 9. Error handling

- Errors MUST be handled explicitly and MUST NOT be silently swallowed.
- Errors MUST be surfaced with sufficient context to diagnose them.
- User-facing error messages MUST be safe and MUST NOT leak internal details or
  sensitive data.
- Failures in security- or data-critical paths MUST fail closed.

## 10. Logging

- Logging MUST be structured and machine readable where the runtime allows.
- Logs MUST NOT contain secrets, credentials, tokens or unnecessary personal
  data.
- Log levels MUST be used consistently (`debug`, `info`, `warn`, `error`).
- Logs MUST be sufficient for incident analysis without exposing sensitive data.

## 11. Performance

- Performance requirements MUST be defined per project where they matter.
- Premature optimization MUST be avoided. Optimization MUST be driven by
  measurement.
- Known performance risks MUST be documented.

## 12. Scalability

- The system MUST be able to scale to the documented target load.
- Scaling assumptions (horizontal or vertical) MUST be documented.
- Statelessness SHOULD be preferred where it supports scaling.

## 13. Concurrency

- Concurrent access to shared state MUST be synchronized correctly.
- Deadlocks and race conditions MUST be considered during design.
- Blocking operations in concurrency-limited contexts MUST be avoided.

## 14. Resource management

- All acquired resources (files, connections, locks, handles) MUST be released
  deterministically.
- Resource limits and timeouts MUST be defined where they can be exceeded.
- Leaks MUST be treated as defects.

## 15. API architecture

API design MUST follow [API and Integration](api-and-integration.md).

## 16. Database architecture

Database design MUST follow
[Database and Data Management](database-and-data-management.md).

## 17. Backward compatibility

- Public interfaces SHOULD remain backward compatible within a major version.
- Breaking changes MUST follow the deprecation process in
  [Release and Lifecycle](../operations/release-and-lifecycle.md).

## 18. Refactoring

- Refactoring MUST preserve observable behavior.
- Refactoring SHOULD be covered by tests before it is performed.
- Refactoring MUST be done in focused changes, not mixed with feature work.

## 19. Technical debt

- Technical debt MUST be tracked as issues with a clear description and impact.
- Technical debt MUST NOT be hidden or silently accepted.
- High-impact technical debt SHOULD be scheduled for resolution.

## 20. Prohibited complexity

The following MUST be avoided: unnecessary abstractions, redundant systems that
duplicate existing capability, and ungrounded technical complexity that does not
serve a concrete requirement.
