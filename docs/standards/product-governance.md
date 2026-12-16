# Product Governance

> **Status:** Binding
> **Scope:** All EpycSolutions Group products and projects
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines responsibilities, decision rights and approval paths for
products and projects.

## 2. Product responsibility

- Every product MUST have a named **product owner** accountable for scope,
  priorities and user value.
- The product owner decides what is built and in which order.

## 3. Technical responsibility

- Every project MUST have a named **technical owner** accountable for
  architecture, quality and technical decisions.
- The technical owner decides how something is built.

## 4. Architecture decisions

- Significant architecture decisions MUST be recorded as ADRs and approved by
  the technical owner.
- Decisions that affect multiple products MUST be aligned across the affected
  owners.

## 5. Feature approvals

- New features MUST be described in an issue and prioritized by the product
  owner.
- Features with security, privacy or compliance impact MUST involve the
  responsible functions before release.

## 6. Breaking changes

- Breaking changes MUST be approved by the technical owner.
- They MUST include a migration path and a deprecation period unless an emergency
  justifies an exception (see
  [Release and Lifecycle](../operations/release-and-lifecycle.md)).

## 7. Technical debt

- Technical debt MUST be recorded, prioritized and owned.
- The technical owner is accountable for keeping technical debt manageable.

## 8. Security incidents

- Security incidents MUST follow the process in
  [SECURITY.md](../../SECURITY.md) and
  [Security and Privacy](../security/security-and-privacy.md).
- Incidents MUST have a named incident owner.

## 9. Quality approvals

- A release MUST NOT be published without the required quality gates
  (tests, review, documentation, changelog).
- The technical owner approves the technical quality; the product owner approves
  the release scope.

## 10. Cross-project rules

- Rules that affect multiple projects MUST be defined at the group level and
  recorded in this standard.
- A project MUST NOT override a group rule without a documented deviation (see
  [Standard Hierarchy](standard-hierarchy.md)).

## 11. Roles summary

| Role | Accountable for |
| --- | --- |
| Product owner | Scope, priorities, user value, release scope |
| Technical owner | Architecture, quality, technical decisions, releases |
| Maintainer | Merges, reviews, standards compliance, repository settings |
| Incident owner | Coordinating the response to a security incident |
