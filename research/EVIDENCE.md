# AudioRelay — Evidence Log

Raw, reproducible evidence backing the findings in this folder. All commands were
run against the installed bundle `/Applications/AudioRelay.app` (arm64 build of
AudioRelay 0.27.5). Outputs are summarized where large; nothing proprietary is
reproduced in bulk.

## 1. Bundle contents listing

Command:

```
ls -l /Applications/AudioRelay.app/Contents/
```

Output (summarized):

```
_CodeSignature/   app/   Info.plist   MacOS/   PkgInfo   Resources/   runtime/
```

Confirms the jpackage-style bundle layout.

## 2. `Info.plist` values

Command:

```
cat /Applications/AudioRelay.app/Contents/Info.plist
```

Key/value pairs observed:

- `CFBundleIdentifier` = `com.azefsw.audioconnect`
- `CFBundleName` = `AudioRelay`
- `CFBundleExecutable` = `AudioRelay`
- `CFBundleIconFile` = `AudioRelay.icns`
- `CFBundleShortVersionString` = `0.27.5`
- `CFBundleVersion` = `27500`
- `LSMinimumSystemVersion` = `10.13`
- `LSApplicationCategoryType` = `Unknown`
- `NSMicrophoneUsageDescription` = "AudioRelay requires your microphone to
  capture your device's audio."
- `NSHighResolutionCapable` = `true`
- `NSHumanReadableCopyright` = `Copyright (C) 2021`

## 3. Code signature

Command:

```
codesign -dvvv /Applications/AudioRelay.app
```

Observed:

```
Identifier=com.azefsw.audioconnect
Format=app bundle with Mach-O thin (arm64)
CodeDirectory ... flags=0x10000(runtime)
Authority=Developer ID Application: Asapha Halifa (MG5W5V48V8)
Authority=Developer ID Certification Authority
Authority=Apple Root CA
Timestamp=2. Apr 2023 at 15:52:48
Info.plist entries=17
TeamIdentifier=MG5W5V48V8
Runtime Version=11.1.0
Sealed Resources version=2 rules=13 files=141
```

Confirms hardened runtime, signer identity, team id, thin arm64 slice.

## 4. Native launcher stub

Command:

```
file /Applications/AudioRelay.app/Contents/MacOS/AudioRelay
ls -l /Applications/AudioRelay.app/Contents/MacOS/
```

Observed:

```
/Applications/AudioRelay.app/Contents/MacOS/AudioRelay: Mach-O 64-bit executable arm64
-rwxr-xr-x@ 1 davidstuwe admin 181552 Apr 2 2023 AudioRelay
```

Confirms the 181,552-byte arm64 launcher stub.

## 5. `app/` payload listing

Command:

```
ls -l /Applications/AudioRelay.app/Contents/app/
```

Observed:

```
-rw-r--r--@ 1 davidstuwe admin      270 Apr  2  2023 AudioRelay.cfg
-rw-r--r--@ 1 davidstuwe admin 37164371 Apr  2  2023 audiorelay.jar
```

(`.jpackage.xml` is present as a hidden file.)

## 6. `AudioRelay.cfg`

Command:

```
cat /Applications/AudioRelay.app/Contents/app/AudioRelay.cfg
```

Observed:

```
[Application]
app.classpath=$APPDIR/audiorelay.jar
app.mainclass=com.azefsw.audioconnect.desktop.app.MainKt

[JavaOptions]
java-options=-Djpackage.app-version=27500
java-options=-XX:+UseZGC
java-options=-Xms100m
java-options=-XX:SoftMaxHeapSize=300m
java-options=-Xmx1g
```

## 7. `.jpackage.xml`

Command:

```
cat /Applications/AudioRelay.app/Contents/app/.jpackage.xml
```

Observed:

```
<jpackage-state version="17.0.5" platform="macOS">
  <app-version>27500</app-version>
  <main-launcher>AudioRelay</main-launcher>
  <signed>true</signed>
</jpackage-state>
```

## 8. Bundled JVM `release`

Command:

```
cat /Applications/AudioRelay.app/Contents/runtime/Contents/Home/release
```

Observed:

```
JAVA_VERSION="17.0.5"
MODULES="java.base java.datatransfer java.xml java.prefs java.desktop
         java.instrument java.logging java.management java.security.sasl
         java.naming java.scripting java.transaction.xa java.sql
         jdk.accessibility jdk.crypto.ec jdk.localedata jdk.unsupported"
```

## 9. Jar entry count and native libraries

Command:

```
unzip -l /Applications/AudioRelay.app/Contents/app/audiorelay.jar | tail -1
unzip -l /Applications/AudioRelay.app/Contents/app/audiorelay.jar | grep -i dylib
unzip -l /Applications/AudioRelay.app/Contents/app/audiorelay.jar | grep -c localization/
```

Observed:

```
78344317                     13484 files
20208224   libskiko-macos-arm64.dylib
      64   libskiko-macos-arm64.dylib.sha256
21251968   libskiko-macos-x64.dylib
      64   libskiko-macos-x64.dylib.sha256
37
```

Confirms ~78 MB uncompressed over 13,484 entries, bundled Skiko dylibs for both
architectures, and 37 localization entries.

## 10. Obfuscation

Observed by listing jar entries: top-level class names are single/double letters
(e.g., `a.class`, `A.class`, `aA.class`). Real package structure hidden.

## 11. Localization resources

Path inside the jar: `localization/`. Base file:
`comazefswaudioconnectresources_mokoBundle.properties` plus locale variants
(ar, cs, de, es, fa, fr, hu, in, it, ja, ko, nl, nn, pl, pt-rBR, ro, ru, sk, sl,
th, tr, uk, vi, zh-rCN, zh-rTW, and more). Plurals:
`comazefswaudioconnectresources_mokoPluralsBundle.properties`
(`hours_ago`, `minutes_ago`).

The base English bundle contains keys for: `server_title`, `player_title`,
`settings_title`, `error_logs_title`, `player_connect_by_address_*`,
`running_stat_issue_*`, `opus_encoder_error_*`, `volume_boost_*`,
`mic_noise_suppression_title`, `automatic_gain_control_effect`,
`echo_cancellation_effect`, `system_audio_effects_title`,
`audio_device_selection_*`, `audio_capture_error_*`, `player_output_mic_*`,
`server_multi_devices_requires_premium`, `tray_menu_item_*`,
`settings_*`, `update_*`, `player_stats_*`, `server_capture_latency`,
`settings_advanced_event_sync_title`,
`settings_advanced_play_silence_during_capture_title`, and device icon keys.

## 12. Service provider files (`META-INF/services/`)

- `java.util.spi.ResourceBundleControlProvider` →
  `com.azefsw.audioconnect.resources.MokoResourceBundleControlProvider`
- `org.tinylog.provider.LoggingProvider` → `org.tinylog.core.TinylogLoggingProvider`
- `org.tinylog.writers.Writer` → ConsoleWriter, FileWriter, JdbcWriter,
  LogcatWriter, RollingFileWriter, SharedFileWriter, JsonWriter
- `org.tinylog.policies.Policy` → DailyPolicy, DynamicPolicy, MonthlyPolicy,
  StartupPolicy, SizePolicy
- `org.tinylog.converters.FileConverter` → GzipFileConverter
- `org.tinylog.configuration.ConfigurationLoader` → PropertiesConfigurationLoader

## 13. Sentry debug metadata

`META-INF/…/sentry-debug-meta.properties`:

```
io.sentry.ProguardUuids=109beafb-e774-5a39-a57d-5f7521df6499
```

Plus `META-INF/native-image/io.sentry/sentry/` (reflect-config.json,
native-image.properties).

## 14. Jar string scan (library markers)

Scanning printable strings inside the jar produced:

- Present: `okhttp`, `ktor`, `protobuf`, `opus`, `ogg`, `udp`, `rtp`,
  `coreaudio`, `NAudio` (low count), `portaudio`, `jain` (1, low).
- Absent: `netty`, `grpc`, `jmdns`, `flac`, `vorbis`, `speex`, `libopus`.

`Inference:` audio codec Opus/Ogg; Protobuf serialization; UDP/RTP transport;
PortAudio audio I/O; okhttp/ktor HTTP.

## 15. Build date and arch notes

- File timestamps: Apr 2 2023.
- Launcher: arm64 thin only.
- Jar: ships both `libskiko-macos-arm64.dylib` and `libskiko-macos-x64.dylib`
  (the jar is cross-arch, but this `.app` is arm64-only).

## 16. Extracted artifacts in this repository

- `/Users/davidstuwe/Developer/EUTERPE/research/_raw/localization/` — the
  `.properties` files.
- `/Users/davidstuwe/Developer/EUTERPE/research/_raw/META-INF/services/` — the
  service provider files.
- `/Users/davidstuwe/Developer/EUTERPE/research/_raw/sentry-debug-meta.properties`
  — Sentry metadata.
