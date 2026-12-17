# AudioRelay — Dependencies

Catalog of the libraries and technologies evidenced in AudioRelay 0.27.5, with
the method used to confirm each. "Confirmed" means a direct artifact was
observed; "Inference" means it is deduced from an artifact.

## Runtime and packaging

| Technology | Status | How confirmed |
| --- | --- | --- |
| Java runtime `17.0.5` | Confirmed | `runtime/Contents/Home/release` → `JAVA_VERSION="17.0.5"` |
| JPMS custom runtime image | Confirmed | `MODULES="java.base … jdk.unsupported"` in `release` |
| jpackage | Confirmed | `.jpackage.xml` `<jpackage-state version="17.0.5">`, `AudioRelay.cfg` `$APPDIR` |
| Native launcher stub (arm64) | Confirmed | `file` → Mach-O arm64; 181,552 bytes; jpackage main launcher |
| ZGC (`-XX:+UseZGC`) | Confirmed | `AudioRelay.cfg` JavaOptions |
| Heap bounds (`-Xms100m`, `-Xmx1g`, `-XX:SoftMaxHeapSize=300m`) | Confirmed | `AudioRelay.cfg` |
| Hardened runtime + Developer ID | Confirmed | `codesign -dvvv` |

## Application stack

| Technology | Status | How confirmed |
| --- | --- | --- |
| Kotlin | Confirmed | `app.mainclass=com.azefsw.audioconnect.desktop.app.MainKt` (`MainKt` = Kotlin top-level main) |
| Kotlin Multiplatform | Inference | moko-resources + shared mobile/desktop locale/device-strings in one jar |
| Compose Multiplatform (Desktop) | Inference | Skiko dylibs present; Skiko = Skia bindings for JetBrains Compose |
| Skiko | Confirmed | `libskiko-macos-arm64.dylib`, `libskiko-macos-x64.dylib` + `.sha256` inside jar |
| moko-resources | Confirmed | Service file `java.util.spi.ResourceBundleControlProvider` = `com.azefsw.audioconnect.resources.MokoResourceBundleControlProvider`; `localization/comazefswaudioconnectresources_mokoBundle*.properties`; `…mokoPluralsBundle.properties` |

## Logging and error reporting

| Technology | Status | How confirmed |
| --- | --- | --- |
| tinylog | Confirmed | `META-INF/services/org.tinylog.provider.LoggingProvider` = `org.tinylog.core.TinylogLoggingProvider` |
| tinylog writers | Confirmed | ConsoleWriter, FileWriter, JdbcWriter, LogcatWriter, RollingFileWriter, SharedFileWriter, JsonWriter |
| tinylog policies | Confirmed | DailyPolicy, DynamicPolicy, MonthlyPolicy, StartupPolicy, SizePolicy |
| tinylog converter | Confirmed | GzipFileConverter |
| tinylog config loader | Confirmed | PropertiesConfigurationLoader |
| Sentry | Confirmed | `META-INF/native-image/io.sentry/sentry/*` (reflect-config.json, native-image.properties) |
| Sentry ProGuard integration | Confirmed | `sentry-debug-meta.properties` → `io.sentry.ProguardUuids=109beafb-…` |

`Inference:` The `io.sentry.ProguardUuids` value indicates the build uploaded a
ProGuard/R8 mapping to Sentry for de-obfuscating stack traces in reports.

## Audio

| Technology | Status | How confirmed |
| --- | --- | --- |
| Opus codec | Inference | jar string scan: `opus` present; UI `opus_encoder_error_title` |
| Ogg container | Inference | jar string scan: `ogg` present |
| PortAudio | Inference | jar string scan: `portaudio`; UI `audio_capture_error_portaudio_error` |
| CoreAudio host API | Inference | jar string scan: `coreaudio` present (macOS backend) |
| NAudio (Windows) | Inference | jar string scan: `NAudio` present (low count) |
| RNNoise | Confirmed | UI: `mic_noise_suppression_title` = "Noise suppression (RNNoise)" |
| WASAPI (Windows exclusive/shared) | Inference | UI errors: exclusive mode, channel count, audio enhancements |

`Unknown:` Exact Opus configuration and the audio I/O library version/ABI.

## Networking

| Technology | Status | How confirmed |
| --- | --- | --- |
| Protocol Buffers | Inference | jar string scan: `protobuf` present |
| UDP | Inference | jar string scan: `udp` present |
| RTP | Inference | jar string scan: `rtp` present |
| okhttp | Inference | jar string scan: `okhttp` present |
| ktor | Inference | jar string scan: `ktor` present |
| TCP control socket | Confirmed | UI: `server_client_listener_error` = "Failed to open a TCP socket on port %s" |
| LAN discovery | Inference | UI: "Servers" list, `player_server_not_found` |

Confirmed **absent** from the jar string scan: `netty`, `grpc`, `jmdns`,
`flac`, `vorbis`, `speex`, `libopus`. `jain` appears once (low count).

## Obfuscation

| Technology | Status | How confirmed |
| --- | --- | --- |
| ProGuard / R8 | Inference | single/double-letter top-level class names; Sentry `ProguardUuids` metadata; `META-INF/native-image/io.sentry/sentry/reflect-config.json` |

## Desktop platform features

| Feature | Status | How confirmed |
| --- | --- | --- |
| System tray (Show/Hide/Quit) | Confirmed | UI `tray_menu_item_*` |
| Launch on startup | Confirmed | UI `settings_startup_launch_switch_button` |
| Auto-update | Confirmed | UI `settings_update_*`, `update_*` |

## Version and build metadata

| Field | Value | Source |
| --- | --- | --- |
| App version | 0.27.5 (build 27500) | `Info.plist` |
| jpackage version | 17.0.5 | `.jpackage.xml` |
| Java version | 17.0.5 | `release` |
| Build/sign date | Apr 2 2023 | timestamps + `codesign` Timestamp |
| Bundle id | `com.azefsw.audioconnect` | `Info.plist` |

## EUTERPE dependency choices (contrast)

EUTERPE intentionally does **not** adopt this stack. Planned equivalents:

| AudioRelay (observed) | EUTERPE (planned) |
| --- | --- |
| jpackage + JVM 17.0.5 | Tauri v2 (native shell) |
| Kotlin Multiplatform | Rust core |
| Compose Multiplatform + Skiko | React |
| PortAudio (Inference) | Native platform audio APIs |
| Opus/Ogg (Inference) | Independently selected encoder |
| Protobuf + UDP/RTP (Inference) | Original protocol |
| tinylog / Sentry | Chosen logging/telemetry stack |
