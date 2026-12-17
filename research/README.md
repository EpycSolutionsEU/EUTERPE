# EUTERPE Research Notes

This directory contains the clean-room research notes that inform EUTERPE. They
document what the proprietary reference application (AudioRelay,
`com.azefsw.audioconnect`) does, based **only** on evidence collected from the
shipped bundle. Every technical claim is marked as **Confirmed** (directly
observed) or explicitly labeled `Inference:` / `Unknown:`.

These notes describe the reference product and the resulting requirements. They
are not a specification of EUTERPE's own implementation and contain no copied
source code.

## Index

| Document | Topic |
| --- | --- |
| [Overview](OVERVIEW.md) | What the reference application is and its identity/version |
| [Architecture](ARCHITECTURE.md) | Observed process, component and IPC structure |
| [Audio Pipeline](AUDIO_PIPELINE.md) | Capture, mixing and streaming pipeline |
| [Networking](NETWORKING.md) | Discovery, pairing and transport |
| [UI/UX](UI_UX.md) | Screens, navigation and interaction model |
| [Feature Catalog](FEATURE_CATALOG.md) | Catalogued features and their evidence |
| [Dependencies](DEPENDENCIES.md) | Observed third-party components |
| [Limitations](LIMITATIONS.md) | Known limits and open questions |
| [Evidence](EVIDENCE.md) | Evidence log and provenance |
| [Reimplementation Roadmap](REIMPLEMENTATION_ROADMAP.md) | Derived implementation notes |

## Raw captures

`research/_raw/` holds raw captures (extracted resource bundles, localization
files and tool output). These files are **not** versioned: they are bulky,
machine-specific dumps that only serve as local working material. The directory
is listed in the repository [`.gitignore`](../.gitignore).
