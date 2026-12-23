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
## [0.2.0-alpha] - 2026-12-23

**The Mixer Audio** - this release rebuilds the mixer end to end. The tray
pop-up and the main window now share one per-application mixer surface with real
per-application volume, mute and boost, live level meters, per-application
routing, configurable audio ducking and an optional EUTERPE virtual audio
device.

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
- One shared mixer surface on macOS, Windows and Linux, rendered by the same
  React code in the system-tray pop-up and in the main window. Every source is
  one row with its icon and name, a live level meter, mute and volume, plus, for
  applications, a volume boost and routing to a chosen output device. The pop-up
  switches between the output and the input devices, offers an edit mode in
  which rows are reordered by dragging or by typing a priority number, lets
  devices be hidden and applications be pinned or ignored, and carries a quit
  action bound to a keyboard shortcut. The layout (density, pinned, ignored and
  reordered rows) is persisted; boost and per-application routing are reported
  as capabilities and are only offered where the platform backend supports them.
  The tray surface lists real applications only: helper and background
  processes are filtered out, while the main window can still reveal them on
  request through the show-helpers setting.
- Per-application volume, mute and boost. On macOS 14.2+ an application's output
  is re-rendered through a Core Audio Process Tap and a private aggregate device,
  so the per-application gain is real: a source can be attenuated or, as a
  genuine boost, raised above 100%. Boost has three stages above unity (up to
  4x); the boost control shows one chevron per stage, the fader and its read-out
  stay in the plain 0-100% range, and a click is reflected immediately and then
  reconciled with the value the backend reports. An application is addressed as
  one unit, so a browser's helper processes move with it.
- Live output level metering for the system mix and for individual applications,
  read from passive Core Audio taps that leave the audible signal untouched.
  Input endpoints are never metered on their own, so listing a microphone does
  not open a capture stream on it.
- Routing of a single application's output to a chosen output endpoint, offered
  on backends that report the `per_process_routing` capability.
- Detection of wireless Bluetooth audio endpoints on macOS, Windows and Linux.
  The backend reports whether an endpoint is served over Bluetooth, and both the
  mixer and the devices section group these endpoints under a dedicated
  "Connected devices" area, kept separate from the regular output and input
  device lists. Input endpoints are still never activated on their own, so a
  paired phone's microphone is not started by listing it.
- User-initiated connection of a wireless endpoint on macOS. Apple Continuity
  capture devices (a connected iPhone or iPad microphone, reported by CoreAudio
  with the `'ccwd'` / `'ccwl'` transport) are now recognised as wireless and
  listed alongside the Bluetooth devices under "Connected devices". A "Connect"
  action on such an endpoint opens it (which is what makes macOS establish the
  Bluetooth or Continuity link) and selects it as the system default. The
  connection is only ever driven by this explicit user action; nothing is
  connected on its own.
- Audio ducking with configurable profiles. A profile lowers the volume of the
  other applications while its trigger is active and raises it again afterwards.
  Its trigger is either a call running in a chosen application (the behaviour
  the feature had before profiles existed) or one of those applications simply
  playing audio. Each profile carries a default reduction and optional
  per-application rules that either use the default, apply a custom reduction or
  never lower the application; a configurable grace period holds a profile for a
  moment after its trigger goes silent so the volume does not flap. A master
  switch in the tray turns the whole feature off, which restores every lowered
  application at once. The engine is the single writer of a ducked volume, and a
  previous plain ducking setting is migrated into a first profile. Profiles,
  triggers and rules are edited in the settings, which also shows the live
  status.
- Rebindable keyboard shortcuts. A shortcut is window-scoped — it applies while
  an EUTERPE window is focused instead of being registered as a global hotkey,
  so the chord is not taken away from other applications. Each shortcut has a
  per-platform default (Command on macOS, Alt on Windows and Linux) and can be
  re-recorded, reset to its default and is persisted; a change applies at once
  without re-registering the listener. The tray's quit action is bound through
  it.
- Pinning and ignoring of applications in the tray. A pinned application stays
  listed even while it is silent; an ignored application also stays listed but
  is drawn greyed out, so it can be kept out of the way without losing it.
- Bringing an application to the front from the tray. Clicking an application's
  icon in the normal (non-edit) view asks the window system to activate the
  application. The action is offered only where the backend reports the
  `process_activation` capability (macOS today), so the affordance never appears
  where it would do nothing.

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
- macOS now uses the same tray popup as Windows and Linux instead of a separate
  native AppKit menu bar mixer. The native menu bar implementation was removed,
  so every platform shares one tray surface. On Linux, closing the main window
  keeps the application running in the tray.
- Application navigation now runs on `react-router`. The previous hand-rolled
  section state was replaced by one route per section, a layout route that
  renders the active section and bottom-bar `NavLink`s, so the highlighted entry
  and the current route always agree. A hash router is used because the desktop
  shell serves the UI without a server that could rewrite paths back to
  `index.html`.
- Writing a per-application volume or mute no longer blocks the desktop UI
  thread: the command is dispatched off the UI thread and the process mapping it
  needs is taken from the one the level meter already built, so starting an
  application's Core Audio render path (its first attenuation or boost) no
  longer freezes the window or re-enumerates every process on each click.
- The interface is translated through `i18next` instead of the previous
  hand-rolled dictionary. Keys are flat and dotted, the chosen language is
  stored through the Tauri store plugin (the same `settings.json` that holds the
  shortcuts) instead of a browser-local store, and the document's language
  attribute is kept in sync.
- The frontend is organised by feature: the former `sections/` and
  `components/euterpe/` trees were replaced by `features/` (one directory per
  screen) and `ui/` (the shared design system, now including a set of audio
  widgets). The desktop shell's Tauri commands and its cloud bridge were split
  from two large files into per-domain modules (`commands/`, `cloud/`). Both are
  internal reorganisations; the command names and the visible interface are
  unchanged apart from the changes listed here.
- Level metering reads all visible channels in one batched call and refreshes
  much faster — the tray polls every 100 ms instead of every 600 ms — instead of
  issuing one request per channel.
- Animations are controlled by one setting for the whole interface rather than
  the tray alone: it switches the eased transitions, the row entrances and the
  gliding sliders on or off, and turning it off leaves a completely static UI.
- The tray pop-up is a rounded, transparent floating panel with a shadow
  instead of the previous plain opaque window, and it suppresses the browser's
  context menu together with the reload and inspector shortcuts.

### Fixed

- The macOS menu bar tray icon was blurry. Tauri's tray builder hands the bitmap
  to the menu bar at one point per pixel, so the status symbol was upscaled on
  Retina displays and looked soft. The symbol is now rendered at 2x and the same
  scale is passed to the tray, keeping it sharp.
- The application could activate a connected phone's microphone on its own. The
  live level meter opened a real capture stream on every visible input endpoint,
  so a phone (for example over Apple Continuity) lit up as "in use" without any
  user action. Input endpoints are no longer metered automatically, so no
  capture stream is opened on them; the microphone is never activated by itself.
- The window could not be moved by dragging the custom topbar, because the
  `core:window:allow-start-dragging` permission was not granted. The topbar is
  now a proper drag region (the whole bar, including the brand), so the window
  moves when grabbed anywhere on it while buttons and inputs stay clickable.
- The tray mixer did not appear while another application was in full screen.
  macOS never admits a regular window into another application's full-screen
  Space, so the popup stayed on the desktop Space and was never seen. The popup
  is now a non-activating `NSPanel` carrying the `FullScreenAuxiliary` collection
  behavior, so it shows over a full-screen application as it does over the
  desktop. On Windows and Linux the popup keeps using the platform's
  always-on-top window behavior, which covers a borderless full-screen window; no
  window can be drawn over a true exclusive-full-screen application, and a
  Wayland compositor gives a regular window neither positioning nor a way to stay
  above a full-screen window.
- Applications whose audio is rendered by a helper process were missing from the
  mixer or listed under the helper. An application now adopts the audio rendered
  on its behalf (for example a browser whose sound comes from its WebKit helper)
  and is listed as one entry, so it appears as soon as it plays.
- The application level meter followed the signal before the per-application
  volume was applied, so lowering an application left its meter running high.
  The meter is now measured after the gain, so it reflects the level that is
  actually played.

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

---

## Release notes conventions

- Group entries under `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` and
  `Security`.
- Reference related issues or pull requests where useful.
- One entry may link to a migration note for breaking changes.
- Unreleased changes accumulate under `[Unreleased]` until a release is tagged.
- When a release is tagged, move the entries under a new `[X.Y.Z] - YYYY-MM-DD`
  heading and add a fresh empty `[Unreleased]` section.
