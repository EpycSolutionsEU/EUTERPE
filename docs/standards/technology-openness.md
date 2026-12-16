# Technology Openness

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

The EpycSolutions Group Development Standard is technology-independent. It MUST NOT
force the selection of a programming language, framework, database or runtime.
This document defines how technology choices are made and documented.

## 2. No mandated technology

- The standard MUST NOT require any specific language, framework or database.
- Every technology decision MUST be justified by the project's requirements.
- A technology MUST be chosen for fitness, maintainability, security and
  long-term support, not for novelty alone.

## 3. Supported and expected technologies

The following technologies are commonly used within EpycSolutions Group and MUST be
supported by the standard. This list is not exhaustive:

Languages and runtimes: TypeScript, JavaScript, Rust, Python, Java, Node.js.
Frontend: React, Vue.
Desktop: Tauri.
Databases and stores: PostgreSQL, Redis, SQLite.
Containers: Docker.

Additional technologies MAY be used if the selection criteria in section 4 are
satisfied.

## 4. Technology selection criteria

Before adopting a technology, a project MUST evaluate:

- Fitness for the concrete requirement.
- Security record and history of security fixes.
- Maintenance status and release cadence.
- License compatibility (see
  [Dependency and Open Source Management](../development/dependency-and-open-source.md)).
- Ecosystem maturity and available skills.
- Total cost of ownership and vendor lock-in.
- Reproducibility of builds with the technology.

## 5. Universal rules and technology-specific guidelines

- The universal rules of this standard apply to every technology.
- Where a technology has specific conventions (for example formatting, project
  layout, dependency tools), a technology-specific guideline MAY be added.
- A technology-specific guideline MUST NOT contradict the universal rules.

## 6. Documentation of choices

Every significant technology decision MUST be recorded as an Architecture
Decision Record (see [Architecture](../architecture/README.md)). The record MUST
name the alternatives considered and the reason for the decision.
