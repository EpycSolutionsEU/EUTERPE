# EUTERPE

![CI](https://github.com/EpycSolutionsEU/EUTERPE/actions/workflows/ci.yml/badge.svg?branch=dev)

EUTERPE is the cross-platform audio management, mixing, remote control and
bidirectional streaming platform by EpycSolutions Group.

---

## 1. Project Name

**EUTERPE**

## 2. Short description

EUTERPE is a cross-platform audio platform: it manages local audio sources,
mixes them, exposes live level metering, and sends and receives audio
bidirectionally between devices on the same local network. It runs as a desktop
application (Tauri v2) and targets mobile platforms (Android and iOS) from the
same core.

## 3. Project objective

Provide a native, dependency-light and privacy-respecting audio management and
streaming platform. The core engine is an independent, clean-room implementation
in Rust that does not reuse any third-party application code, assets or wire
protocol. Audio processing stays local: mixing, metering, device handling and
direct device-to-device streaming run on the client. Accounts, cloud sync,
subscriptions and entitlements run through the central EUTERPE backend
(`euterpe-server`), operated by EpycSolutions Group; releases and updates are
published and distributed through GitHub.

## 4. Development Name

**EpycSolutions Group**

## 5. Project status

**Alpha (pre-release).** Current version: `0.1.0`. EUTERPE has not been
published as a release yet. The desktop application builds and runs on macOS and
the mobile targets are scaffolded; individual features are under active
development. See [`CHANGELOG.md`](CHANGELOG.md) for the development state.

## 6. Features

- **Audio input selection** - choose the capture device used by EUTERPE without
  ever switching the system default input automatically.
- **Live level metering** - real-time RMS and peak levels computed from actual
  audio samples, with fast-attack / slow-release smoothing.
- **Local mixer** - grouped view of audio sources (System, Applications,
  Virtual devices, External devices) with stable ordering.
- **Optional virtual audio device** - a virtual device that is never installed
  by default and is only offered when it is genuinely available.
- **LAN discovery and pairing** - devices on the local network are discovered
  and paired over an independently designed protocol.
- **Bidirectional streaming** - send and receive audio between devices.
- **Accounts, cloud sync and billing** - a mandatory, centrally operated account
  backend (`euterpe-server`) provides sign-in, cloud sync of settings and mixer
  profiles, subscriptions and server-side entitlements. Local audio features do
  not depend on it.
- **Bilingual interface** - German and English.
- **Signed automatic updates** - releases are published for all desktop
  platforms and installed applications receive signed updates through the Tauri
  updater (see [Releases](docs/operations/euterpe-releases.md)).
- **Cross-platform targets** - desktop (Tauri v2) plus Android and iOS.

## 7. Tech stack

| Layer | Technology |
| --- | --- |
| Desktop shell | Tauri v2 |
| Core engine | Rust (Cargo workspace) |
| Frontend | React 18 + TypeScript (strict) |
| Build tool | Vite 5 |
| Styling | Tailwind CSS v4 |
| Icons | Lucide |
| Backend | Rust (axum) with SQLite (`rusqlite`) |
| CI | GitHub Actions |

The Cargo workspace contains:

- `packages/euterpe-core` - platform-independent audio engine and host, with the
  macOS, Windows and null platform backends.
- `packages/euterpe-agent` - headless control-plane and LAN-discovery agent.
- `packages/euterpe-server` - central account, cloud-sync and billing backend.
- `application/src-tauri` - the thin Tauri v2 desktop shell.

## 8. Prerequisites

- **Rust** (stable toolchain) and Cargo.
- **Node.js 20+** and npm.
- The **Tauri v2 system dependencies** for the platform you build on
  (see the [Tauri prerequisites](https://tauri.app/start/prerequisites/)).
- **macOS:** Xcode Command Line Tools. The macOS audio backend uses Core Audio
  process taps, which require macOS 14.2 or later for per-application capture.
- **Mobile:** the Android SDK/NDK or Xcode, initialized with
  `npm run android:init` / `npm run ios:init`.

## 9. Installation

```bash
# 1. Clone the repository
git clone https://github.com/EpycSolutionsEU/EUTERPE.git
cd EUTERPE

# 2. Install frontend dependencies
cd application
npm install

# 3. Build the Rust workspace
cd ..
cargo build
```

## 10. Configuration

Repository-wide defaults are defined by:

- [`.editorconfig`](.editorconfig) - formatting and encoding rules.
- [`.gitattributes`](.gitattributes) - line endings, binary handling, merge rules.
- [`.gitignore`](.gitignore) - ignored files and directories.
- [`.github/labels.yml`](.github/labels.yml) - issue and pull request labels.

Application behavior is configured through the EUTERPE settings interface. The
desktop shell configuration lives in
[`application/src-tauri/tauri.conf.json`](application/src-tauri/tauri.conf.json).

Rust builds require the `EUTERPE_BACKEND_URL` environment variable: it is the
compile-time base URL of the central EUTERPE backend (`env!` in
`euterpe-core`). A build without it fails rather than degrading into a
local-only mode. In CI and release builds the value comes from the repository
variable `EUTERPE_BACKEND_URL`; set it locally before running `cargo`, for
example `export EUTERPE_BACKEND_URL=https://audio-backend.example.com`.

## 11. Development environment

- Any editor or IDE can be used. Formatting is enforced by `.editorconfig`.
- Run commands from `application` for the frontend and from the repository root
  for the Rust workspace.
- Code comments are written in English.

Common commands:

| Command | Location | Purpose |
| --- | --- | --- |
| `npm run dev` | `application` | Start the Vite dev server (frontend only). |
| `npm run typecheck` | `application` | Type-check the frontend. |
| `npm run build` | `application` | Type-check and build the frontend. |
| `npm run desktop:dev` | `application` | Run the full desktop app (Tauri dev). |
| `npm run desktop:build` | `application` | Build the desktop app (Tauri release). |
| `cargo check --workspace --all-targets` | repository root | Check the Rust workspace. |
| `cargo test --workspace` | repository root | Run the Rust tests. |

## 12. Usage and start

```bash
# Run the full desktop application
cd application
npm run desktop:dev

# Run only the frontend against the Tauri dev URL
npm run dev

# Run the central backend
cargo run -p euterpe-server
```

## 13. Project structure

```text
.
├── application/               # The single EUTERPE application
│   ├── src/                   # React 18 + TypeScript frontend
│   └── src-tauri/             # Rust desktop shell (Tauri v2) and configuration
├── packages/                  # Reusable Rust packages (Cargo workspace members)
│   ├── euterpe-core/          # Platform-independent audio engine and host
│   ├── euterpe-agent/         # Headless control-plane / discovery agent
│   └── euterpe-server/        # Central account / sync / billing backend
├── docs/                      # Binding EpycSolutions documentation set
│   ├── architecture/          # Architecture documentation and ADRs
│   ├── development/           # Development, Git and dependency guidance
│   ├── operations/            # CI/CD, DevOps and release documentation
│   ├── security/              # Security, privacy and AI/automation standards
│   └── standards/             # Binding engineering standards
├── agents/                    # Agent Governance Standard (rules, roles, templates)
├── research/                  # Clean-room research notes (raw captures untracked)
├── .github/                   # Issue forms, PR template, workflows, labels
├── AGENTS.md                  # Entry point for AI agents
├── Cargo.toml                 # Rust workspace definition
├── README.md
├── CONTRIBUTING.md
├── CONTRIBUTORS.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
├── SUPPORT.md
├── CHANGELOG.md
├── LICENSE.md
├── .editorconfig
├── .gitattributes
└── .gitignore
```

The Cargo build output is written to `.build/target` (configured in
[`.cargo/config.toml`](.cargo/config.toml)); it is not part of the source tree.

## 14. Documentation

- [Documentation index](docs/README.md)
- [Engineering Constitution](docs/standards/engineering-constitution.md)
- [Standard hierarchy](docs/standards/standard-hierarchy.md)
- [Project initialization](docs/development/project-initialization.md)
- [Git workflow](docs/development/git-workflow.md)
- [CI/CD](docs/operations/ci-cd.md)
- [EUTERPE releases](docs/operations/euterpe-releases.md)
- [Agent Governance Standard](AGENTS.md) and [agent rules](agents/README.md)
- [EUTERPE research notes](research/OVERVIEW.md)

## 15. Contribution

See [CONTRIBUTING.md](CONTRIBUTING.md) for prerequisites, branch conventions,
commit conventions, the pull request process and quality requirements.

## 16. Contributors

See [CONTRIBUTORS.md](CONTRIBUTORS.md).

## 17. Security

See [SECURITY.md](SECURITY.md). Security vulnerabilities must never be reported
through public issues or pull requests; use the private process described there.

## 18. License

EUTERPE is released under the **EpycSolutions Group Public Source License,
Version 1.0**. The full terms are in [`LICENSE.md`](LICENSE.md).

## 19. Support

Technical questions and problems are handled by the central EpycSolutions Group
support:

- **Email:** [support@epycsolutions-group.eu](mailto:support@epycsolutions-group.eu)

See [SUPPORT.md](SUPPORT.md) for what a support request should contain. Security
vulnerabilities MUST NOT be reported through this channel; follow the private
process in [SECURITY.md](SECURITY.md).

## 20. Contact

General business and other enquiries:

- **Email:** [contact@epycsolutions-group.eu](mailto:contact@epycsolutions-group.eu)

## 21. Community

EpycSolutions Group uses Discord as the official community and communication
platform:

- **Discord:** [EpycSolutions Group Discord](https://discord.gg/fRQTnHYrek)
