# AudioRelay — Overview

This document is part of the EUTERPE clean-room research notes. It summarizes
what the proprietary application AudioRelay is, based **only** on the confirmed
evidence collected from the shipped bundle at `/Applications/AudioRelay.app`.
Every technical claim is either marked as **Confirmed** (directly observed) or
explicitly labeled `Inference:` / `Unknown:`.

## What the application is

AudioRelay is a desktop (and, per its own localization strings, mobile) audio
streaming tool. Its own in-app help text describes two primary roles:

- **Server** — "Send audio from this device to another" (Confirmed, from the
  English localization bundle `help_server_description`).
- **Player** — "Receive the audio of another device" (Confirmed,
  `help_player_description`).

The documented use cases (Confirmed, help-card strings) are:

- Send audio played on this computer to another device.
- Send the input of a connected microphone to another device.
- Listen to the audio of another device on this computer.
- Use another device as a microphone input.

A third top-level screen is **Settings** (Confirmed, `settings_title`).

## Identity and version

| Field | Value | Source |
| --- | --- | --- |
| Bundle name | AudioRelay | `Info.plist` `CFBundleName` |
| Bundle identifier | `com.azefsw.audioconnect` | `Info.plist` `CFBundleIdentifier` |
| Short version | `0.27.5` | `Info.plist` `CFBundleShortVersionString` |
| Build version | `27500` | `Info.plist` `CFBundleVersion` |
| Minimum OS | macOS 10.13 | `Info.plist` `LSMinimumSystemVersion` |
| Copyright | Copyright (C) 2021 | `Info.plist` `NSHumanReadableCopyright` |
| File dates | Apr 2 2023 | filesystem timestamps |

Package identity of the vendor prefix (`azefsw`) is inferred (Inference) from
the bundle identifier `com.azefsw.audioconnect`; the public distributor name is
not established by the inspected files.

## Code signing

Confirmed by `codesign -dvvv`:

- Authority chain: `Developer ID Application: Asapha Halifa (MG5W5V48V8)` →
  `Developer ID Certification Authority` → `Apple Root CA`.
- `TeamIdentifier=MG5W5V48V8`.
- Hardened runtime enabled (`flags=0x10000(runtime)`).
- Format: `app bundle with Mach-O thin (arm64)`.
- Signing timestamp: `2. Apr 2023 at 15:52:48`.

## Tech stack summary (high level)

Confirmed packaging facts:

- It is a **jpackage-bundled JVM application** (`.jpackage.xml`,
  `AudioRelay.cfg`, `runtime/`).
- Java runtime: **17.0.5** (`runtime/Contents/Home/release`).
- Main class: `com.azefsw.audioconnect.desktop.app.MainKt` (Kotlin).
- Application payload: a single `audiorelay.jar` (~37 MB compressed, ~78 MB
  uncompressed, 13,484 entries), obfuscated at the top level.

Inferred stack (from non-obfuscated resources and native libraries — see
`DEPENDENCIES.md` for the per-finding justification):

- **Kotlin Multiplatform** application code.
- **Compose Multiplatform** desktop UI via **Skiko** (`libskiko-macos-*.dylib`).
- **moko-resources** for localization (`MokoResourceBundleControlProvider`).
- **tinylog** for logging.
- **Sentry** for error reporting.
- **Protocol Buffers** for message serialization.
- **Opus** codec in an **Ogg** container for audio compression.
- **PortAudio** for desktop audio capture/playback (Inference).
- Audio carried over **UDP/RTP**.

## What EUTERPE reimplements

EUTERPE is an independent clean-room reimplementation. It targets the same
user-facing problem space (send/receive audio between devices on a LAN) but
deliberately uses a different implementation stack and an independently designed
protocol. EUTERPE does **not** reuse AudioRelay's code, assets, obfuscation
mapping, or wire protocol. This is invariant across all EUTERPE documents.

Divergence summary (details in `ARCHITECTURE.md` and
`REIMPLEMENTATION_ROADMAP.md`):

| Concern | AudioRelay (observed) | EUTERPE (planned) |
| --- | --- | --- |
| Runtime | Bundled JVM 17.0.5 | Native Rust core |
| UI | Compose Multiplatform (Skiko) | React |
| Shell | jpackage native launcher stub | Tauri v2 |
| Protocol | Unknown; not recovered | Original, independent protocol |
| Direction | Server/Player modes | Full-duplex simultaneous |

## Scope of these notes

The documents in this folder are advisory evidence summaries. They intentionally
avoid reproducing proprietary code or long verbatim text. Where AudioRelay
behavior is inferred rather than observed, it is labeled `Inference:`. Where it
could not be established at all, it is labeled `Unknown:`.
