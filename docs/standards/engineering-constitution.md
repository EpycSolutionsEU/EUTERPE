# Engineering Constitution

> **Status:** Binding - highest authority within the EpycSolutions Group Development Standard
> **Scope:** All EpycSolutions Group projects, repositories, products and services
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This constitution is the supreme instance of the EpycSolutions Group Development
Standard. Every other standard, guideline and project-specific rule is
subordinate to it. Where a subordinate rule conflicts with this constitution,
this constitution prevails.

## 2. Normative keywords

The keywords below are binding throughout the standard:

| Keyword | Meaning |
| --- | --- |
| **MUST** | An absolute requirement. Non-compliance blocks a merge or release. |
| **MUST NOT** | An absolute prohibition. |
| **SHOULD** | A strong recommendation. A deviation requires a documented justification (see [Standard hierarchy](standard-hierarchy.md)). |
| **SHOULD NOT** | A strong discouragement. A deviation requires a documented justification. |
| **MAY** | Truly optional. |

## 3. Binding principles

### 3.1 Security by Design

Security MUST be considered from the first design decision. Threats MUST be
identified before implementation. Insecure defaults MUST NOT be shipped.
Cryptographic primitives MUST NOT be invented (see
[Security and Privacy](../security/security-and-privacy.md)).

### 3.2 Privacy by Design

Systems MUST process the minimum personal data necessary. Data protection MUST
be built into the design, not added afterwards. Data minimization, purpose
limitation, retention limits and deletion MUST be defined for every system that
processes personal data.

### 3.3 Secure by Default

Every component MUST be secure with its default configuration. Security-relevant
features MUST be enabled by default. Users SHOULD NOT be required to opt in to
basic security.

### 3.4 Maintainability by Design

Code and documentation MUST be written for long-term maintenance by people who
did not write them. Explicit code is required over implicit behavior. Technical
debt MUST be tracked and addressed (see [Architecture and Engineering](architecture-and-engineering.md)).

### 3.5 Accessibility by Design

User interfaces MUST be usable by people with disabilities. Accessibility MUST
be considered during design, not retrofitted. Conformance goals MUST be stated
per project (see [Frontend and UX](frontend-and-ux.md)).

### 3.6 Internationalization by Design

Systems MUST be prepared for multiple languages, regions and formats from the
start. User-facing text MUST NOT be hard coded (see
[Internationalization](internationalization.md)).

### 3.7 Modular Architecture

Systems MUST be decomposed into cohesive, loosely coupled modules with explicit
boundaries and responsibilities.

### 3.8 Explicit over Implicit

Behavior, configuration, dependencies and side effects MUST be explicit. Hidden
magic, implicit conversions and undocumented side effects MUST be avoided.

### 3.9 Reproducible Builds

Given the same source and configuration, a build MUST produce the same result.
Dependencies MUST be pinned where reproducibility requires it. Lockfiles
required for reproducible builds MUST be committed.

### 3.10 Testability by Design

Systems MUST be designed so that they can be tested. Untestable design is a
defect. Test levels and expectations follow
[Testing and Quality Assurance](testing-and-quality-assurance.md).

### 3.11 Minimal Complexity

The simplest design that satisfies the requirements MUST be preferred. Unjustified
abstractions, redundant systems and speculative generality MUST NOT be added (see
[Architecture and Engineering](architecture-and-engineering.md)).

### 3.12 Production-Grade Quality

Deliverables MUST be production ready. Prototypes and experiments MUST be
clearly marked as such and MUST NOT be shipped as production systems.

## 4. Long-term requirements

Every project MUST remain maintainable, traceable, secure and extensible over
its whole lifecycle. No implementation MAY be optimized exclusively for
short-term functionality at the expense of these properties.

## 5. Validity and binding force

- This constitution applies to all current and future EpycSolutions Group projects.
- Adopted projects MUST comply with it.
- Project-specific standards MUST NOT silently weaken any requirement of this
  constitution.
- Deviations MUST follow the documented deviation process in the
  [Standard hierarchy](standard-hierarchy.md).

## 6. Hierarchy

The order of authority is:

1. This Engineering Constitution.
2. The engineering standards under `docs/standards/`.
3. Product standards.
4. Project-specific standards.

See [Standard hierarchy](standard-hierarchy.md) for detail and the deviation
process.
