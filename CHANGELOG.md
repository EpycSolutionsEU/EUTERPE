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

### Changed

- _none_
## [0.1.0-alpha.1] - 2026-12-18

### Fixed

- Windows MSI (WiX) bundling failed with `optional pre-release identifier in app
  version must be numeric-only`. The WiX/MSI version is now set explicitly
  (`bundle.windows.wix.version`) and no longer derived from the application
  version, so the release-channel suffix can be kept everywhere else while the
  Windows installer uses a numeric-only version.

## [0.1.0-alpha] - 2026-12-18

### Added

- EUTERPE desktop application: Tauri v2 shell with a React 18 + TypeScript
  (strict) + Vite 5 + Tailwind CSS v4 frontend.
- `packages/euterpe-core`: platform-independent audio engine and host with macOS,
  Windows and null platform backends.
- `packages/euterpe-agent`: headless control-plane and LAN-discovery agent.
- `packages/euterpe-server`: self-hostable account, cloud-sync and billing backend
  (axum + SQLite).
- Audio input selection that never switches the system default input
  automatically.
- Live RMS and peak level metering computed from real audio samples.
- Local mixer with grouped, stably ordered sources (System, Applications,
  Virtual devices, External devices).
- Optional virtual audio device support that is never installed by default.
- Central design-token system (`--euterpe-*` variables) and the reusable EUTERPE
  component library under `application/src/components/euterpe/`.
- Bilingual interface (German / English).
- Signed desktop auto-updater: the application checks the release feed on
  startup and installs a newer version after an explicit user confirmation.
- GitHub Actions release pipeline that builds the application for every
  supported desktop platform (macOS Apple Silicon and Intel, Linux, Windows),
  signs the updater artifacts and, for a `v*` tag, publishes a GitHub Release
  with the change notes and the updater manifest.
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

- Repository layout reorganised: the reusable Rust crates moved to
  `packages/` and the single application moved to `application/`.
- The Cargo build output is written to `.build/target` (via `.cargo/config.toml`)
  instead of a `target/` directory next to the sources.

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
