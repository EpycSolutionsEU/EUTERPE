# EpycSolutions Group Development Standard

<!--
  CI status badge - enable after the repository is published on GitHub.
  Replace OWNER/REPO with the real owner and repository name.

  ![CI](https://github.com/OWNER/REPO/actions/workflows/ci.yml/badge.svg?branch=dev)
-->

A binding, technology-independent engineering and repository foundation standard
for all current and future EpycSolutions Group software projects.

---

## 1. Project Name

**EpycSolutions Group Development Standard**

This repository is the canonical reference and the reusable **GitHub Repository
Template** for the standard.

## 2. Short description

The EpycSolutions Group Development Standard defines the binding rules, structures and
templates that every EpycSolutions Group project must follow: engineering principles,
architecture, security, privacy, frontend quality, internationalization,
databases, APIs, tests, Git workflow, documentation, CI/CD, release lifecycle,
governance and compliance.

## 3. Project objective

Provide one complete, verifiable and long-term maintainable foundation that can
be applied to small applications as well as large platforms, APIs, desktop
applications, mobile applications, backend systems, libraries and infrastructure
projects - for human developers and AI-assisted tooling such as Trae alike.

## 4. Development Name

**EpycSolutions Group**

## 5. Project status

Active. The standard is maintained and versioned. Individual adopting projects
carry their own status, which is documented in their repository.

## 6. Features

- A central Engineering Constitution that defines the binding principles.
- An Agent Governance Standard that defines how AI agents act responsibly on
  EpycSolutions Group projects.
- Standards for architecture, security, privacy, frontend, i18n, database, API,
  testing, DevOps, documentation, dependencies, AI/automation and release.
- A uniform Git workflow with `dev` and `release` branches.
- Ready-to-use GitHub Issue Forms, a pull request template and a label system.
- A technology-agnostic CI baseline built on GitHub Actions.
- A documented initialization flow for bootstrapping new repositories.
- Repository templates: README, CONTRIBUTING, CONTRIBUTORS, CODE_OF_CONDUCT,
  SECURITY, CHANGELOG, `.editorconfig`, `.gitattributes`, `.gitignore`.

## 7. Tech stack

The standard itself is written in Markdown, YAML and basic shell scripting and
requires no application runtime. The standard is deliberately
**technology-independent** and does not prescribe any programming language,
framework or database.

## 8. Prerequisites

- Git.
- A GitHub account and repository for adopting projects.
- No local runtime is required to read or adopt the standard.

## 9. Installation

Adopting the standard in a new project:

1. Create a new repository from this template, or copy the foundation files into
   an existing repository.
2. Follow the initialization flow in
   [`docs/development/project-initialization.md`](docs/development/project-initialization.md).
3. Replace all clearly marked placeholders (for example `OWNER/REPO`). The
   central EpycSolutions Group contact values (support, contact and Discord) are
   **not** placeholders and MUST NOT be replaced with invented project
   addresses.
4. Configure the required branch protection rules described in
   [`docs/operations/branch-protection.md`](docs/operations/branch-protection.md).

## 10. Configuration

Configuration is project specific. Repository-wide defaults are defined by:

- [`.editorconfig`](.editorconfig) - formatting and encoding rules.
- [`.gitattributes`](.gitattributes) - line endings, binary handling, merge rules.
- [`.gitignore`](.gitignore) - ignored files and directories.
- [`.github/labels.yml`](.github/labels.yml) - label definitions.

## 11. Development environment

Any text editor or IDE can be used. Recommended editor settings are enforced by
`.editorconfig`. The CI baseline runs on GitHub Actions and requires no local
setup beyond Git.

## 12. Usage and start

There is no application to start. To use the standard:

- Read the [Engineering Constitution](docs/standards/engineering-constitution.md)
  first; it has the highest priority within this standard.
- Apply the relevant standards from [`docs/standards/`](docs/standards).
- Use the templates in [`.github/`](.github) for issues and pull requests.

## 13. Project structure

```text
.
├── .github/
│   ├── ISSUE_TEMPLATE/        # Issue Forms and their configuration
│   ├── workflows/             # GitHub Actions workflows
│   ├── labels.yml             # Label definitions
│   └── PULL_REQUEST_TEMPLATE.md
├── docs/
│   ├── architecture/          # Architecture documentation and ADRs
│   ├── development/           # Development, Git and dependency guidance
│   ├── operations/            # CI/CD, DevOps and release documentation
│   ├── security/              # Security, privacy and AI/automation standards
│   └── standards/             # Binding engineering standards
├── agents/                    # Agent Governance Standard (rules, templates, roles)
├── README.md
├── CONTRIBUTING.md
├── CONTRIBUTORS.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
├── CHANGELOG.md
├── LICENSE.md
├── AGENTS.md                  # Entry point for AI agents
├── .editorconfig
├── .gitattributes
└── .gitignore
```

## 14. Documentation

- [Documentation index](docs/README.md)
- [Engineering Constitution](docs/standards/engineering-constitution.md)
- [Standard hierarchy](docs/standards/standard-hierarchy.md)
- [Standard manifest and verification](docs/standards/standard-manifest.md)
- [Project initialization](docs/development/project-initialization.md)
- [Agent Governance Standard](AGENTS.md) and [agent rules](agents/README.md)

## 15. Contribution

See [CONTRIBUTING.md](CONTRIBUTING.md) for prerequisites, branch conventions,
commit conventions, the pull request process and quality requirements.

## 16. Contributors

See [CONTRIBUTORS.md](CONTRIBUTORS.md).

## 17. Security

See [SECURITY.md](SECURITY.md). Security vulnerabilities must never be reported
through public issues or pull requests; use the private process described there.

## 18. License

This repository is released under the EpycSolutions Group Public Source
License, Version 1.0. The full terms are in [`LICENSE.md`](LICENSE.md).

When adopting this standard, respect the license of the adopting project and do
not create or modify a `LICENSE` file without an explicit decision (see
[`docs/development/dependency-and-open-source.md`](docs/development/dependency-and-open-source.md)).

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

> [!NOTE]
> The addresses above are the central EpycSolutions Group standard values
> delivered by this template. They MUST NOT be replaced with invented,
> project-specific addresses during initialization. Project-specific support or
> contact options MAY only be added when explicitly provided by the project
> owner, in addition to the values above.
