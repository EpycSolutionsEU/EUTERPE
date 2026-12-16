# AudioRelay — Limitations

This document records the **boundaries** of what this research established, the
licensing constraints for EUTERPE, and specific things EUTERPE cannot or should
not clone.

## Obfuscation limits

Confirmed: the top-level class names inside `audiorelay.jar` are single/double
letters (e.g., `a.class`, `A.class`, `aA.class`).

Consequences:

- **No recoverable class or package names.** The real package structure is
  hidden. Only a few non-obfuscated resource identifiers survive
  (`com.azefsw.audioconnect.resources.*`, `org.tinylog.*`, and the main class
  `com.azefsw.audioconnect.desktop.app.MainKt`).
- **No recoverable call graph, threading model, or module boundaries.** The
  internal architecture is not observable.
- **No recoverable algorithmic details** for effects, buffering, or scheduling.

`Inference:` Obfuscation was performed with ProGuard/R8, evidenced by
single-letter naming plus the Sentry `ProguardUuids` metadata
(`io.sentry.ProguardUuids=109beafb-…`) and `reflect-config.json`.

## Protocol is not recovered

- The exact **wire protocol** (packet layout, framing, headers, handshake,
  versioning) is **Unknown**.
- The exact **discovery protocol** is **Unknown**.
- The **Protobuf message schema** is **Unknown** (only the presence of a
  `protobuf` marker was observed).
- The **control socket port** and any multiplexing scheme are **Unknown**.

Consequence: EUTERPE cannot and must not reproduce AudioRelay's protocol, and
cannot rely on captured behavior as a spec. EUTERPE designs its own protocol.

## Audio configuration is not recovered

- **Opus settings** (bitrate, frame size, complexity, FEC, DTX, channel mapping)
  are **Unknown**.
- **PortAudio** use is an **Inference** (from the `portaudio` string marker), not
  a directly observed API call.
- **Buffer size / jitter-buffer algorithm** is **Unknown** (only the existence
  of a "Buffer" stat and an "underflow" signal is confirmed).
- **Effect parameters** (RNNoise model, AGC targets, echo cancellation config)
  are **Unknown**.

## Licensing and clean-room boundaries

EUTERPE is an independent clean-room reimplementation. It must **not**:

- Copy, decompile-and-reuse, or re-derive AudioRelay source code.
- Reproduce AudioRelay's obfuscation mapping, class names, or internal
  identifiers.
- Reproduce AudioRelay's wire protocol, discovery format, or Protobuf schema.
- Reuse AudioRelay's **assets** (icons, images, `.icns`, sound clips) or its
  **localization files** verbatim. The localization text is proprietary and is
  only summarized here for feature enumeration.
- Imitate AudioRelay's trademarks, name, or branding.
- Depend on AudioRelay's shipped `.dylib`s (e.g., Skiko) or bundled JVM.

Permitted: describing publicly observable behavior at a functional level and
implementing equivalent functionality with original code, assets, and protocol.

## Platform-specific limitations observed

- **macOS per-process volume is not a universal API.** AudioRelay's volume
  control in the observed build is a single **Volume boost** with a Gain (dB),
  i.e., a global gain applied to the stream — not per-application volume. macOS
  does not provide a stable public API for arbitrary per-app output/capture
  volume, so EUTERPE's planned **per-application volume control** (see roadmap)
  will require platform-specific mechanisms (e.g., process taps on supported
  versions, or a virtual device), and cannot assume a universal API.
- **Virtual microphone is Windows-only** in AudioRelay (confirmed: driver
  strings require Windows 10). The macOS build evidences no virtual mic path.
- **Exclusive-mode capture** issues are Windows-centric (confirmed error
  strings), reflecting WASAPI behavior.

`Unknown:` AudioRelay behavior on Linux/other platforms beyond the device-icon
strings.

## What EUTERPE cannot clone (summary)

| Item | Why |
| --- | --- |
| Class/package structure | Obfuscated and unrecoverable; also proprietary |
| Wire protocol / discovery | Not recovered; legal boundary |
| Protobuf schema | Not recovered; legal boundary |
| Opus/effect parameters | Not recovered at runtime |
| Assets and localization text | Proprietary; legal boundary |
| Bundled runtime / dylibs | Proprietary third-party components |
| Branding / name | Trademark |

## What EUTERPE can do instead

- Re-implement equivalent functionality with original architecture
  (Tauri v2 + Rust + React).
- Define an original, documented protocol.
- Choose its own codec/transport and expose richer features (full-duplex,
  per-app volume where the platform allows, remote mixer API).

See `REIMPLEMENTATION_ROADMAP.md`.
