# AudioRelay — Architecture

This document describes the **packaging and runtime model** of the observed
AudioRelay 0.27.5 macOS bundle, based on confirmed evidence, and states where
EUTERPE deliberately diverges.

## Bundle layout (Confirmed)

`/Applications/AudioRelay.app/Contents` contains:

```
_CodeSignature/   Code signing resources
app/              Application payload (jar + launcher config)
MacOS/            Native launcher stub executable
Resources/        Bundle resources
runtime/          Bundled Java runtime (JPMS image)
Info.plist
PkgInfo
```

Confirmed file sizes / facts:

- `Contents/MacOS/AudioRelay` — 181,552-byte Mach-O 64-bit executable (arm64),
  the jpackage native launcher stub.
- `Contents/app/AudioRelay.cfg` — 270 bytes.
- `Contents/app/audiorelay.jar` — 37,164,371 bytes.
- `Contents/app/.jpackage.xml` — jpackage state file.
- `Contents/runtime/Contents/Home/release` — JVM module descriptor.

## Execution chain

Confirmed chain of execution:

```
Contents/MacOS/AudioRelay        (native launcher stub, arm64)
        │  reads AudioRelay.cfg
        ▼
Bundled JVM 17.0.5               (Contents/runtime)
        │  app.classpath=$APPDIR/audiorelay.jar
        │  app.mainclass=com.azefsw.audioconnect.desktop.app.MainKt
        ▼
audiorelay.jar                   (obfuscated application code)
        │  Skiko native libs (Compose desktop rendering)
        ▼
Compose Multiplatform UI  +  Kotlin Multiplatform logic
```

### Launcher configuration (Confirmed — `AudioRelay.cfg`)

```
app.classpath=$APPDIR/audiorelay.jar
app.mainclass=com.azefsw.audioconnect.desktop.app.MainKt
java-options=-Djpackage.app-version=27500
java-options=-XX:+UseZGC
java-options=-Xms100m
java-options=-XX:SoftMaxHeapSize=300m
java-options=-Xmx1g
```

Confirmed implications:

- `MainKt` indicates a Kotlin entry point (top-level `main`).
- ZGC (a low-pause generational/region collector on JDK 17) is selected,
  consistent with latency-sensitive audio work.
- Heap is bounded (`-Xmx1g`) with a soft max of 300 MB and a 100 MB initial heap.

### jpackage state (Confirmed — `.jpackage.xml`)

```
<jpackage-state version="17.0.5" platform="macOS">
  <app-version>27500</app-version>
  <main-launcher>AudioRelay</main-launcher>
  <signed>true</signed>
</jpackage-state>
```

This confirms the app was produced by the JDK `jpackage` tool with a bundled
runtime, then code-signed.

### Bundled JVM (Confirmed — `release`)

```
JAVA_VERSION="17.0.5"
MODULES="java.base java.datatransfer java.xml java.prefs java.desktop
         java.instrument java.logging java.management java.security.sasl
         java.naming java.scripting java.transaction.xa java.sql
         jdk.accessibility jdk.crypto.ec jdk.localedata jdk.unsupported"
```

Confirmed: a **custom, trimmed runtime** (not a full JDK). `java.desktop`
supports AWT/Swing interop used by Compose Desktop; `jdk.crypto.ec` supports
EC TLS for HTTPS; `java.prefs` backs settings persistence.

## Application internals

Confirmed:

- Top-level class names in the jar are obfuscated (single/double letters such as
  `a.class`, `A.class`, `aA.class`). Real package structure is hidden.
- Non-obfuscated **resources** survive: `localization/*.properties`,
  `META-INF/services/*`, and `META-INF/native-image/io.sentry/*`.
- Native libraries inside the jar:
  `libskiko-macos-arm64.dylib` and `libskiko-macos-x64.dylib` (plus `.sha256`
  companions).

`Inference:` The desktop UI is built with **Compose Multiplatform** because
AudioRelay ships Skiko (JetBrains' Skia binding for Compose Desktop) and the
resources include Compose/Skiko-native artifacts.

`Inference:` The same codebase also targets mobile (Android/iOS) because the
localization bundle and device-icon strings reference Android, Android TV and
iOS devices, and moko-resources is a Kotlin Multiplatform library.

`Unknown:` The concrete package layout, module boundaries, class graph, thread
model, and internal APIs cannot be recovered from the obfuscated jar.

## Application modes (Confirmed)

Three top-level screens are confirmed by localization keys and help text:

- **Server** (`server_title`) — capture and send audio.
- **Player** (`player_title`) — receive and play audio.
- **Settings** (`settings_title`), with an additional **Logs** screen
  (`error_logs_title`, `settings_logs_title`).

`Inference:` Server and Player are mutually exclusive "modes" rather than
simultaneous roles; the strings describe them as separate screens and the mic
mode string `mic_mode_is_required` implies mode-dependent behavior.

## Where EUTERPE deliberately diverges

EUTERPE is a clean-room reimplementation; it must **not** copy AudioRelay's
code, assets, obfuscation mapping, or protocol. The planned architecture:

| Layer | AudioRelay (observed) | EUTERPE (planned) |
| --- | --- | --- |
| Shell / packaging | jpackage native launcher stub | **Tauri v2** |
| Core logic | Kotlin Multiplatform (obfuscated) | **Rust core** |
| UI | Compose Multiplatform + Skiko | **React** |
| Runtime | Bundled JVM 17.0.5 | Native (no JVM) |
| Audio I/O | PortAudio (Inference) | Native platform audio APIs |
| Codec | Opus/Ogg (Inference) | Independently chosen encoder |
| Transport | UDP/RTP (Inference) | Original protocol |
| Direction | Server/Player modes | Full-duplex simultaneous |

Rationale for divergence (Inference / project intent):

- A **native Rust core + Tauri** avoids shipping a JVM (~large runtime image)
  and gives direct control over realtime audio threads.
- A **React UI** decouples presentation from the Rust core and favors rapid,
  testable UI iteration.
- An **original protocol** avoids any legal/technical dependency on the
  unrecovered AudioRelay wire format and enables EUTERPE's expanded features
  (full-duplex, per-application volume, remote mixer API).

See `REIMPLEMENTATION_ROADMAP.md` for the milestone mapping.
