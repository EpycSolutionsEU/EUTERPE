# Changelog

All notable changes to this repository are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Entries must reflect the actual development state. Do not invent versions,
dates, features or fixes.

---

## [Unreleased]

### Added

- Optional EUTERPE virtual audio device, installable from the application. The
  application downloads the driver package for the current platform from the
  GitHub release, stores it in its application-support directory and installs it
  only after an explicit user action; the device is reported as installed only
  when the operating system actually lists it. The release pipeline builds and
  attaches one package per platform: a CoreAudio `AudioServerPlugIn` for macOS
  (signed with a Developer ID when one is configured), a PipeWire configuration
  fragment for Linux, and a WDM/PortCls WaveRT driver for Windows. System-wide
  installation prompts for administrator rights on macOS and Windows; the app
  never installs a driver on its own.
- Opt-in, pseudonymous analytics: a client SDK in `euterpe-core` (consent-gated
  capture, a fixed event and property catalogue, a bounded local queue) and the
  matching ingest, aggregation, dashboard and retention maintenance in
  `euterpe-server`. Analytics never uses an account session, never joins an event
  to an account and never sends an IP address or a device identifier; it is never
  on the local audio path, so local audio keeps working while analytics is off or
  the backend is unreachable.
- Role-based access control in the backend: roles and permissions defined in code
  (`user`, `analyst`, `admin`), a route-level permission check, and an admin
  surface for assigning roles and reading aggregated analytics.
- In-app auto-updater: an installed release checks for updates on startup and,
  when one is found, downloads, installs and relaunches into it unattended.
  Development builds keep the explicit install action, so a published release
  never overwrites a working build.

### Changed

- The EUTERPE backend (`euterpe-server`) is now a mandatory part of the product
  architecture for its intended features instead of an optional add-on. Account,
  authentication, e-mail verification, login/logout, password reset, profiles,
  sessions, devices, cloud sync of settings and mixer profiles, subscriptions
  and server-side entitlements always run through the central backend. The
  previously configurable backend endpoint and the "not configured" local-only
  mode were removed: the backend base URL is now a compile-time constant
  (`EUTERPE_BACKEND_URL`), so a build without it fails rather than silently
  degrading. Local audio features (mixer, source discovery, volume, metering,
  local devices and profiles) and direct device-to-device audio keep working
  without the backend. Releases, update checks, version checks, release metadata
  and download assets remain on GitHub and were not moved into the backend.
- The application version was raised from `0.1.0-alpha.2` to `0.2.0-alpha`.

### Fixed

- _none_

## [0.1.0-alpha.2] - 2026-12-18

### Fixed

- Windows: the application did not open at all. The WASAPI backend initialised
  the process main thread as a multi-threaded apartment (MTA), which conflicts
  with the single-threaded apartment WebView2 requires, so the window could not
  be created. All Windows audio COM calls now run on a dedicated MTA thread and
  the UI thread stays in a single-threaded apartment.
- macOS: the menu bar mixer icon needed two clicks to open and did not close when
  clicking elsewhere ([#1](https://github.com/EpycSolutionsEU/EUTERPE/issues/1),
  [#2](https://github.com/EpycSolutionsEU/EUTERPE/issues/2)). The application is
  now activated before the popover is shown, so the first click opens it and the
  transient popover dismisses on an outside click.
- macOS: closing the main window quit the whole application and removed the menu
  bar mixer ([#3](https://github.com/EpycSolutionsEU/EUTERPE/issues/3)). The main
  window now hides instead of closing, keeping the audio host and the menu bar
  status item running; clicking the Dock icon brings the window back.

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
- `packages/euterpe-server`: central account, cloud-sync and billing backend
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
