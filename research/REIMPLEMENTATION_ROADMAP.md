# EUTERPE — Reimplementation Roadmap

Maps the evidenced AudioRelay 0.27.5 feature set onto EUTERPE milestones
M1–M5, then lists EUTERPE's deliberate expansions beyond AudioRelay. Feature
definitions come from the confirmed evidence in this folder.

EUTERPE stack: **Tauri v2** shell + **Rust core** + **React** UI, with an
**original protocol**. It does not reuse AudioRelay's protocol, code, assets, or
localization text.

## Milestones

### M1 — Foundation and local mixer

Core scaffolding and non-networked functionality.

- Tauri v2 + Rust core + React project skeleton.
- Audio device enumeration (inputs/outputs, system default, refresh) —
  equivalent to AudioRelay's `audio_device_selection_*` behavior, reimplemented
  with native platform APIs (no PortAudio dependency).
- Capture and playback of local audio with device selection.
- **Local mixer** (EUTERPE expansion): mix/route local sources without any
  network involved.
- Settings shell: device name, dark theme, language, launch-on-startup,
  start-minimized, minimize-to-tray.
- Logging and (opt-in) error reporting.

Exit criteria: device list + capture/playback work locally; mixer produces a
monitored output; settings persist.

### M2 — Original protocol and single-stream streaming

Networking built from scratch (no AudioRelay protocol reuse).

- **Original wire protocol** definition (framing, versioning, handshake).
- LAN discovery for servers.
- Connect-by-address (IP/hostname) with resolution error handling.
- Server mode (send) and Player mode (receive), one stream, mirroring
  AudioRelay's Server/Player split.
- Encoding/decoding with an independently selected codec (EUTERPE's own choice,
  informed by — but not copied from — AudioRelay's Opus/Ogg approach).
- Basic transport statistics: bytes, time, latency, packet loss, out-of-order.
- Automatic reconnection with "connecting" / "reconnecting" states.

Exit criteria: two EUTERPE instances stream audio over a LAN with live stats and
reconnection.

### M3 — Quality, latency, and resilience

Match AudioRelay's player/server quality features.

- Jitter buffer with "buffer" / "average latency" / "max latency" / "underflow"
  reporting (equivalent to `player_stats_*`).
- Server "capture latency" and "no sound detected" indicators.
- Volume boost with Gain (dB) and clipping warning.
- Audio effects parity: noise suppression, automatic gain control, echo
  cancellation, plus "system audio effects" separation.
- Advanced options analogous to EventSync (event-driven capture) and continuous
  capture (silence playout to avoid idle glitches).
- Device-error surfacing: access denied, device modified, exclusive mode, CPU
  overload.

Exit criteria: stable, low-latency streaming with quality diagnostics and
effects.

### M4 — Desktop integration, update, and i18n

- System tray: Show / Hide / Quit.
- Auto-update flow: check, retry, download, install, changelog.
- Dark theme and language selection with many locales; extensible i18n catalog.
- About / version / licenses / privacy screens.
- Error reporting toggle.

Exit criteria: shipping-grade desktop UX with updates and localization.

### M5 — Expansions and monetization-aware features

EUTERPE's differentiators beyond AudioRelay (see below) plus any premium gating.

- Full-duplex simultaneous streaming.
- Per-application volume control (platform-permitting).
- Remote mixer control API.
- Native mobile apps.
- Optional premium-style gating of advanced features (EUTERPE's own model).

Exit criteria: EUTERPE delivers capabilities AudioRelay does not (see
expansions), on desktop and mobile.

## Feature → milestone mapping

| AudioRelay feature (evidenced) | EUTERPE milestone | Notes |
| --- | --- | --- |
| Audio device selection / refresh | M1 | Native APIs, original impl |
| System default device | M1 | |
| Settings (device name, theme, language, startup, minimize) | M1 / M4 | Split across foundation and integration |
| Tray Show/Hide/Quit | M1 / M4 | |
| Server mode | M2 | |
| Player mode | M2 | |
| LAN discovery ("Servers") | M2 | Original discovery protocol |
| Connect by address | M2 | |
| Compression (Opus/Ogg) | M2 | EUTERPE selects its own codec |
| Stats: bytes/time | M2 | |
| TCP control / transport | M2 | Original transport, no AudioRelay protocol |
| Reconnection | M2 | |
| Jitter buffer / latency / underflow stats | M3 | |
| Capture latency / no sound detected | M3 | |
| Volume boost (Gain dB) | M3 | |
| Noise suppression / AGC / echo cancellation | M3 | |
| System audio effects | M3 | |
| EventSync / continuous capture | M3 | Equivalent concepts, original impl |
| Device error handling | M3 | |
| Auto-update | M4 | |
| Dark theme / language | M4 | |
| Logs screen | M1 / M4 | |
| Premium multi-device | M5 | EUTERPE decides its own gating |
| Virtual mic (Windows) | M5 | Platform-specific; original driver approach |
| Mobile apps (icon strings imply) | M5 | Native mobile |

## EUTERPE expansions beyond AudioRelay

These are EUTERPE goals that go **beyond** the observed AudioRelay feature set.
They are project intent, not derived from AudioRelay evidence.

1. **Full-duplex simultaneous streams.** AudioRelay's UI presents mutually
   exclusive Server and Player modes (Confirmed by distinct mode strings).
   EUTERPE will allow sending and receiving at the same time.
2. **Per-application volume control on macOS and Windows.** AudioRelay's
   observed volume control is a single stream-level **Volume boost** (Confirmed).
   EUTERPE aims for per-app volume. `Inference:` macOS lacks a universal public
   per-app volume API, so this requires platform-specific mechanisms and may be
   version-dependent.
3. **Remote mixer control API.** A network-accessible API to control the mixer
   (levels, routing) from another device or agent. Not evidenced in AudioRelay.
4. **Local mixer independent of network.** Mix and route local audio sources
   without any streaming session (M1). AudioRelay's audio UI is oriented around
   streaming, not a standalone mixer.
5. **Mobile native apps.** EUTERPE plans first-class native mobile clients.
   `Inference:` AudioRelay also targets mobile (device icons, Kotlin
   Multiplatform), but EUTERPE's are independent.
6. **Original protocol.** EUTERPE defines its own protocol (M2) rather than
   reproducing AudioRelay's, which is unrecovered and off-limits
   (see `LIMITATIONS.md`).

## Dependencies between milestones

```
M1 (foundation + local mixer)
   └── M2 (original protocol + streaming)  ── requires M1 audio I/O
          └── M3 (quality/latency/effects)  ── requires M2 streaming
                 └── M4 (integration/update/i18n)
                        └── M5 (expansions)  ── requires M1 mixer + M2 protocol
```

M5 full-duplex and the remote mixer API build on both the M1 local mixer and the
M2 original protocol; per-application volume is independent of networking.
