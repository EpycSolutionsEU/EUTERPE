# Compliance and Legal

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects with relevant legal exposure
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard raises awareness of applicable legal requirements and defines how
they are handled. It does **not** assert blanket legal compliance. Legal
questions MUST be clarified with qualified legal counsel where required.

## 2. Categories of requirements

Requirements MUST be classified as:

- **Mandatory legal requirements** - required by law (for example data
  protection, consumer protection). Non-compliance is not permissible.
- **Contractual obligations** - required by agreements with customers or
  partners.
- **Voluntary quality standards** - adopted by choice for quality reasons.

Each project MUST document which categories apply to it.

## 3. Relevant areas (as applicable)

| Area | Consideration |
| --- | --- |
| GDPR / DSGVO | Lawful basis, data minimization, data subject rights, retention, deletion. |
| TTDSG / successor law | Cookies, terminal device access, consent where required. |
| EU Data Act | Data access and sharing obligations, where applicable. |
| EU AI Act | AI system classification and obligations, where applicable. |
| BFSG | Accessibility requirements for certain products and services, where applicable. |
| Consumer and information duties | Transparency and information obligations. |
| Copyright | Respect for third-party copyright. |
| License law | Compliance with dependency and asset licenses. |
| Accessibility | Minimum accessibility requirements as defined in [Frontend and UX](frontend-and-ux.md). |

## 4. Rules

- Personal data MUST be processed lawfully, fairly and transparently.
- Data minimization and purpose limitation MUST be enforced.
- Data subject rights MUST be implementable.
- Third-party assets and dependencies MUST be license-checked (see
  [Dependency and Open Source Management](../development/dependency-and-open-source.md)).
- Accessibility requirements MUST be treated as mandatory where the BFSG or
  another applicable rule requires them.
- Legal requirements MUST NOT be inferred or assumed by engineering. Where
  unclear, legal review MUST be requested.

## 5. Prohibited claims

- The standard MUST NOT claim blanket legal compliance.
- Documentation MUST NOT state that a product is "fully compliant" without a
  documented legal assessment.

## 6. Privacy by design

Privacy requirements MUST be implemented following
[Security and Privacy](../security/security-and-privacy.md).

## 7. Records

Where required, the following MUST be documented per project:

- The processing purposes and lawful bases.
- The data categories and retention periods.
- The data subject rights process.
- The applicable legal and contractual obligations.
