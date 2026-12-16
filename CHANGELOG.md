# Changelog

All notable changes to this repository are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Entries must reflect the actual development state. Do not invent versions,
dates, features or fixes.

---

## [Unreleased]

### Added

- EUTERPE desktop application: Tauri v2 shell with a React 18 + TypeScript
  (strict) + Vite 5 + Tailwind CSS v4 frontend.
- `crates/euterpe-core`: platform-independent audio engine and host with macOS,
  Windows and null platform backends.
- `crates/euterpe-agent`: headless control-plane and LAN-discovery agent.
- `crates/euterpe-server`: self-hostable account, cloud-sync and billing backend
  (axum + SQLite).
- Audio input selection that never switches the system default input
  automatically.
- Live RMS and peak level metering computed from real audio samples.
- Local mixer with grouped, stably ordered sources (System, Applications,
  Virtual devices, External devices).
- Optional virtual audio device support that is never installed by default.
- Central design-token system (`--euterpe-*` variables) and the reusable EUTERPE
  component library under `apps/desktop/src/components/euterpe/`.
- Bilingual interface (German / English).
- Adoption of the EpycSolutions Group Development Standard foundation:
  `README.md`, `CONTRIBUTING.md`, `CONTRIBUTORS.md`, `CODE_OF_CONDUCT.md`,
  `SECURITY.md`, `SUPPORT.md`, `CHANGELOG.md`, `LICENSE.md`, `AGENTS.md`.
- Standards documentation under `docs/` (architecture, development, operations,
  security, standards).
- Agent Governance Standard rule set under `agents/` (governance, permissions,
  security, privacy, data handling, autonomy, human oversight, approvals,
  development, Git, testing, documentation, communication, tool usage, error
  handling, auditability, task lifecycle, role definitions, incident response,
  exceptions) with templates and role definitions.
- GitHub Issue Forms, pull request template and label system.
- GitHub Actions CI (repository foundation checks + Rust/Node build, typecheck
  and test) and pull request validation workflows.
- Editor and Git configuration: `.editorconfig`, `.gitattributes`, `.gitignore`.
- Repository license: EpycSolutions Group Public Source License (`LICENSE.md`).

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
