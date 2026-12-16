# Changelog

All notable changes to this repository are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Entries must reflect the actual development state. Do not invent versions,
dates, features or fixes.

---

## [Unreleased]

### Added

- Initial EpycSolutions Group Development Standard.
- Engineering Constitution and standards documentation under `docs/standards/`.
- Architecture, development, operations and security documentation.
- GitHub Issue Forms, pull request template and label system.
- GitHub Actions CI and pull request validation workflows.
- Repository foundation files: `README.md`, `CONTRIBUTING.md`,
  `CONTRIBUTORS.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`.
- Repository license: EpycSolutions Group Public Source License (`LICENSE.md`).
- Editor and Git configuration: `.editorconfig`, `.gitattributes`, `.gitignore`.
- EpycSolutions Group Agent Governance Standard: `AGENTS.md` as the agent entry
  point and the `agents/` rule set (governance, permissions, security, privacy,
  data handling, autonomy, human oversight, approvals, development, Git,
  testing, documentation, communication, tool usage, error handling,
  auditability, task lifecycle, role definitions, incident response,
  exceptions).
- Agent templates under `agents/templates/` (agent, task, approval, report,
  incident) and role definitions under `agents/roles/`.
- Central EpycSolutions Group support, contact and community channels
  (`SUPPORT.md`), referenced consistently from `README.md`, `SECURITY.md`,
  `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and the GitHub issue templates.

### Changed

- _none_

### Deprecated

- _none_

### Removed

- _none_

### Fixed

- _none_

### Security

- _none_

---

## Release notes conventions

- Group entries under `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` and
  `Security`.
- Reference related issues or pull requests where useful.
- One entry may link to a migration note for breaking changes.
- Unreleased changes accumulate under `[Unreleased]` until a release is tagged.
- When a release is tagged, move the entries under a new `[X.Y.Z] - YYYY-MM-DD`
  heading and add a fresh empty `[Unreleased]` section.
