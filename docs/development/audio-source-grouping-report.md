# EUTERPE — Bericht: Plattformübergreifende Audio-Source-Discovery und Prozessgruppierung

Dieser Bericht dokumentiert die Überarbeitung der Audio-Source-Discovery und der
Prozessgruppierung plattformübergreifend (macOS, Windows, Linux) gemäß der
achtteiligen Spezifikation. Er beschreibt den realen Code — keine Roadmap und
keine Dummy-Angaben. Alle Quellcode-Kommentare sind dauerhaft auf Englisch; die
Oberfläche bleibt zweisprachig (Deutsch/Englisch, `application/src/lib/i18n.tsx`).

---

## 1. Tatsächliche Ursache des Problems

Das Problem ist ein Architekturproblem, kein macOS-spezifischer Fehler: jede
Plattform hatte ihre eigene, prozess- beziehungsweise sitzungsorientierte
Aufzählung, und es existierte in keinem Backend eine gemeinsame Vorstellung von
einer *logischen Anwendung*.

- **macOS:** Core Audio HAL (`kAudioHardwarePropertyProcessObjectList`) meldet je
  Prozess ein eigenes „Process Object". Ein WebKit-Helfer von Safari
  (`com.apple.WebKit.GPU`) wird dabei als eigenständige Audioquelle mit eigenem
  Bundle angezeigt. Zusätzlich wird dieser Helfer von macOS an `launchd`
  (Parent-PID 1) umgehängt, sodass die Parent-Kette die Zugehörigkeit zu Safari
  nicht mehr ausdrücken kann. Ergebnis: „Safari" **und** „Safari Graphics and
  Media".
- **Windows:** Der Mixer zeigte **eine Spur pro `IAudioSessionControl2`-Session**.
  Mehrere Renderer-/Utility-Prozesse derselben Anwendung (Chrome, Firefox,
  Electron, Discord) wurden damit als getrennte Anwendungen dargestellt.
- **Linux:** Es gab **gar kein Discovery-Backend** — das Ziel fiel auf
  `null::NullBackend` zurück, es wurden keine Anwendungen erkannt.

Gemeinsame Wurzel: Identität wurde aus dem einzelnen Prozess/einer einzelnen
Sitzung abgeleitet (teils sogar aus dem Prozessnamen). Es fehlte der Schritt von
„Betriebssystemprozess" zu „logische Anwendung".

---

## 2. Bisherige und neue Architektur

### Bisher

- Jeder Backend-Pfad zählte Prozesse bzw. Sessions **1:1** als Quelle auf.
- Keine Gruppierung; Helper/Renderer/GPU-Dienste erschienen als eigene Einträge.
- Kein Rückgriff auf verifizierte Anwendungsidentität; Platformadapter waren
  funktional unabhängig.

### Neu

Eine gemeinsame, plattformunabhängige Architektur mit klar getrennten Ebenen:

| Ebene | Bedeutung | Ort im Code |
| --- | --- | --- |
| **Application** | logische installierte/laufende Anwendung | `ApplicationGroup`, `AudioProcess` |
| **Process** | einzelner Betriebssystemprozess | `SourceRecord.pid` |
| **Audio Session** | konkrete Audioquelle/Session | `SourceRecord.session_id` |
| **Audio Activity** | tatsächliche Aktivität + Messwerte | `SourceRecord.is_outputting`, `MeterReading` |
| **Audio Device** | verwendetes Ein-/Ausgabegerät | `AudioDevice` |

Die Plattformmodule **normalisieren** ihre nativen Informationen zu
`SourceRecord`-Werten; die **eine** gemeinsame Grouping-Engine
(`packages/euterpe-core/src/audio/grouping.rs`) erzeugt daraus
`ApplicationGroup`s. Das Frontend stellt ausschließlich die logische Anwendung dar
(`AudioProcess`, ein Eintrag pro Anwendung).

Die drei Backends teilen sich:

- die **Engine** (`group`, `GroupingProfile::MACOS`/`WINDOWS`/`LINUX`,
  `to_audio_process`, `combine_readings`),
- das **Datenmodell** (`SourceRecord`, `RecordClass`, `AudioProcess`),
- die **Konventionen** für Identität, Schlüssel und Messwert-Aggregation.

Damit gibt es **keine drei unabhängigen Implementierungen** der
Gruppierungslogik; die Adapter setzen dieselbe Engine mit unterschiedlichen
`GroupingProfile`-Daten ein.

---

## 3. Änderungen an der Grouping-Engine

`packages/euterpe-core/src/audio/grouping.rs` ist die einzige Stelle, an der
Anwendungen gebildet werden.

**Klassifikation** (`RecordClass`):
`Primary` (benutzerorientierte Anwendung, wird nie gefaltet), `Helper`
(Hintergrundprozess, folgt seinem Owner bzw. Parent), `Unknown` (Engine nutzt
allein die Identitätsbelege).

**Identitäts-Priorisierung** (in dieser Reihenfolge):

1. die Anwendung, für die ein *plattformverifizierter Owner* verantwortlich ist
   (`owner_pid`; macOS „responsible pid"),
2. die Anwendung des Parent-Prozesses (transitiv, für Helper),
3. die eigene verifizierte Anwendungsidentität (Bundle-ID / AppUserModelID /
   Package Family Name / Desktop-Application-ID),
4. der gemeinsame Installations-Root (App-Bundle bzw. Installationsverzeichnis),
5. der Ausführungspfad.

Ein **Prozessname wird nie als Identität** verwendet — nur als Anzeige-Fallback.
Unterschiedliche Anwendungen werden nie aufgrund ähnlicher Prozessnamen
zusammengeführt (Test `similar_process_names_never_merge_applications`).

**Stabile Identität** (`channel_id`): aus dem Gruppierungsschlüssel gebildet
(`app/…`, `root/…`, `exe/…`, und als dokumentierter Notfall `pid/…`). Da der
Schlüssel aus Identität/Root/Executable entsteht, überlebt er das Kommen und
Gehen von Helpern; ohne jede Identität greift erst zuletzt eine PID (instabil,
dokumentiert).

**Dynamik:** `group()` ist eine **reine Funktion** und wird bei jedem Refresh neu
ausgeführt. Neue Prozesse werden automatisch zugeordnet, beendete entfernen sich
ohne die übergeordnete Anwendung oder andere Sessions zu entfernen (Test
`grouping_tracks_process_lifecycle`).

**Messwerte** (`combine_readings`): Aggregation über **Maximum** je Komponente,
niemals Summe (Test `combined_levels_take_the_maximum_and_never_sum`). Jeder
Betriebssystemprozess erscheint in genau einem `SourceRecord`, daher wird kein
Signal doppelt gezählt. Kanalstruktur/Peak bleiben erhalten; bei fehlendem Pegel
gewinnt der handlungsrelevanteste Status.

**Gemeinsame Ausgabe** (`to_audio_process`): ein `AudioProcess` je Anwendung mit
`platform`, `native_app_id`, `process_ids` und `session_ids`, während Anzeigename
und Icon vom repräsentativen (benutzerorientierten) Mitglied stammen.

---

## 4. Änderungen an den Plattformadaptern

### macOS — `packages/euterpe-core/src/platform/macos/mod.rs`

- Normalisiert jedes Core-Audio-Process-Object zu einem `SourceRecord`
  (`read_processes`) und ruft die Engine mit `GroupingProfile::MACOS` auf
  (`groups`).
- **Owner-Bindung über die Responsible-PID-API**
  (`responsibility_get_pid_responsible_for_pid`): faltet Safari-Helfer, die an
  `launchd` umgehängt wurden, zurück in Safari. `parent_pid` bleibt bewusst
  `None`, weil macOS Helfer umhängt.
- `classify` nutzt AppKit-Aktivierung (`Regular`/`Accessory` → `Primary`) und
  Bundle-Marker (`*.xpc`, `*.helper`, `*.gpu`, `*.renderer` → `Helper`).
- Steuerung/Metering laufen über die **Core-Audio-Process-Objekte aller
  Mitglieder** der Gruppe.

### Windows — `packages/euterpe-core/src/platform/windows.rs`

- Normalisiert jede WASAPI-Session (`IAudioSessionManager2` →
  `IAudioSessionControl2`) zu einem `SourceRecord` (`source_record`) und ruft die
  Engine mit `GroupingProfile::WINDOWS` auf (`refresh_sessions` /
  `collect_processes`).
- **Identität:** `GetApplicationUserModelId` und `GetPackageFamilyName`
  (MSIX/UWP) als verifizierte Anwendungsidentität (`process_app_identity`).
- **Prozessbaum:** eine einzige `CreateToolhelp32Snapshot`-Aufnahme
  (`parent_map`) für Parent-IDs aller Prozesse.
- `classify` faltet einen identitätslosen Prozess nur, wenn seine Executable im
  Verzeichnis des Parent-Prozesses liegt (Renderer/Utility).
- **Steuerung:** `ISimpleAudioVolume` je Session; eine Anwendungsregler-Änderung
  wird auf **alle** zugehörigen Sessions gespiegelt. **Metering** je Session über
  `IAudioMeterInformation`, aggregiert durch `combine_readings`.

### Linux — `packages/euterpe-core/src/platform/linux.rs` (neu)

- Neues Backend `LinuxBackend` über die **`pactl`-CLI** (PulseAudio **und**
  PipeWire via `pipewire-pulse`): `list sink-inputs`, `list sinks`/`sources`,
  `info`, `set-sink-input-volume/-mute`, `set-*-volume/-mute`,
  `set-default-sink/-source`.
- Die Textausgabe wird **nur hier** geparst; die Parser sind reine Funktionen mit
  Unit-Tests.
- **Identität ohne Prozessnamen** (in dieser Reihenfolge): Flatpak
  (`FLATPAK_ID` aus `/proc/<pid>/environ`), PipeWire `application.id`
  (nur wenn reverse-DNS), Snap (`/snap/<name>/…`), sonst XDG-Desktop-Entry
  (Index aus `XDG_DATA_HOME`/`XDG_DATA_DIRS` + Flatpak-/Snapd-Exportpfaden).
- **Prozessbaum:** `/proc/<pid>/status` (PPid) und `/proc/<pid>/exe`.
- `classify` faltet einen identitätslosen Prozess nur in einem
  **anwendungsspezifischen** Verzeichnis (`/usr/lib/firefox`, `/opt/google/chrome`);
  geteilte Systemverzeichnisse (`/usr/bin` usw.) sind **kein** Beleg für einen
  gemeinsamen Eigentümer (`is_shared_binary_directory`).
- Steuerung: Lautstärke/Mute werden auf **alle** zur Anwendung gehörenden
  Sink-Inputs gespiegelt. **Metering** ist ehrlich als
  `MeterStatus::Unsupported` gemeldet, weil `pactl`/`wpctl` keinen Live-Peak
  liefern (kein erfundenes Null).
- Registrierung in `platform/mod.rs` (`#[cfg(target_os = "linux")] pub mod linux;`,
  Backend `linux-pulse`).

---

## 5. Testergebnisse pro Plattform

Ausgeführte Befehle (Frontend aus `application`, Rust aus dem Repo-Root):

| Plattform | Befehl | Ergebnis |
| --- | --- | --- |
| macOS (Host, `aarch64-apple-darwin`) | `cargo test -p euterpe-core --lib` | **22 passed, 0 failed** |
| macOS (Host) | `cargo check --workspace --all-targets` | **OK**, keine Warnungen |
| macOS + Linux-Modul (Host, Modul temporär entgated) | `cargo test -p euterpe-core --lib` | **39 passed, 0 failed** (inkl. aller 16 Linux-Adapter-Tests) |
| Windows (`x86_64-pc-windows-gnu`, Cross-Check) | `cargo check -p euterpe-core --target x86_64-pc-windows-gnu` | **OK**, keine Warnungen |
| Linux (`x86_64-unknown-linux-gnu`, Cross) | `cargo check -p euterpe-core --target x86_64-unknown-linux-gnu` | **Blockiert** (siehe Einschränkungen); Modul selbst typgeprüft und getestet (Host) |
| Frontend | `npm run typecheck` | **OK** |
| Frontend | `npm run build` | **OK** (1612 Module) |

Testabdeckung der Engine (simulierte Normalformdaten, ausschließlich Tests):
Safari + WebKit-Helfer (responsible pid), gemeinsamer Installations-Root,
Chrome-Helfer-Marker, Namensgrenzen, ähnliche Prozessnamen, getrennte
Executables, Pfad-Normalisierung, Package-Family-Name, Parent-Tracking, Lifecycle,
PID-Wiederverwendung, stabile Channel-IDs, Linux-Desktop-/Sandbox-IDs,
Maximal-Aggregation, Statushierarchie, Zyklussicherheit.

Zwei in dieser Sitzung gefundene und behobene Fehler:

- **Linux-Monitor-Fehlerkennung:** Eine `Monitor Source:`-Zeile auf einem Sink
  markierte den Sink fälschlich als Monitor. Es zählt nur `Monitor of Sink:`
  (eigener Test). Ursache: die Zeile benennt den Loopback des Sinks, nicht den
  Sink selbst.
- **Linux-Helfer-Heuristik:** Gleiches Verzeichnis wurde pauschal als Helper
  gewertet und hätte unabhängige Programme in `/usr/bin` zusammengeführt. Behoben
  durch `is_shared_binary_directory`.

---

## 6. Noch bestehende Einschränkungen

- **Linux-Metering:** `pactl`/`wpctl` liefern keinen Live-Peak je Stream/Endpoint,
  daher wird Pegel ehrlich als `Unsupported` gemeldet statt eines erfundenen
  Nullwerts. Nur Wiedergabe-Streams (Sink-Inputs) werden gelistet.
- **Linux-Identität:** Streams ohne `application.process.id`, ohne
  Flatpak-/Snap-/Desktop-Zuordnung können keiner Anwendung zugeordnet werden und
  werden **nicht** gelistet (ein Prozessname ist nie eine Identität). Der
  Desktop-Entry-Index wird pro Prozess einmalig aufgebaut (`OnceLock`); neu
  installierte Anwendungen erscheinen daher erst nach einem Neustart.
- **Linux-Cross-Build lokal nicht möglich:** Ein vollständiger Cross-Compile der
  Crate für `x86_64-unknown-linux-gnu` benötigt die ALSA-Entwicklungspakete
  (`cpal` → `alsa-sys`) im Ziell-Sysroot; das lokale macOS-Cross-Toolchain
  enthält sie nicht. Das `linux.rs`-Modul verwendet ausschließlich `std` und
  Crate-Typen und wurde deshalb vollständig auf dem Host typgeprüft und
  unit-getestet. Der native Linux-Build/-Test läuft in der vorhandenen CI
  (`.github/workflows/ci.yml`, Job `build-and-test` auf `ubuntu-latest`, mit
  `libasound2-dev`).
- **Windows-Standardgerätewechsel:** `default_device_switch` ist `false`, da es
  keine öffentliche API gibt (das lebte in `IPolicyConfig`). Wurde nicht gefakt.
- **Windows-`classify`:** teilt die Linux-Absicherung gegen geteilte
  Systemverzeichnisse derzeit nicht (Windows-Programmverzeichnisse sind üblicherweise
  anwendungsspezifisch; gepackte Apps besitzen ohnehin eine Identität). Ein
  Windows-Pendant zu `is_shared_binary_directory` (z. B. `C:\Windows\System32`)
  bleibt ein möglicher Folgeschritt.
- **PID-Fallback:** Nur ein Prozess ganz ohne Bundle/Root/Executable wird über
  `pid/…` identifiziert; dieser Schlüssel ist über Neustarts hinweg instabil
  (dokumentiert und getestet).

---

## 7. Geänderte Dateien (diese Überarbeitung)

- `packages/euterpe-core/src/audio/grouping.rs` — gemeinsame Engine.
- `packages/euterpe-core/src/audio/types.rs` — `Platform`, `native_app_id`,
  `process_ids`, `session_ids`.
- `packages/euterpe-core/src/platform/macos/mod.rs` — macOS-Adapter (Engine,
  Responsible-PID).
- `packages/euterpe-core/src/platform/windows.rs` — Windows-Adapter (Engine,
  AUMID/PFN, Parent-Map).
- `packages/euterpe-core/src/platform/linux.rs` — **neu**, Linux-Adapter.
- `packages/euterpe-core/src/platform/mod.rs` — Linux-Backend registriert.
- `application/src/lib/types.ts` — `AudioProcess` um `platform`,
  `native_app_id`, `process_ids`, `session_ids` erweitert.
- `application/src/sections/LocalMixerSection.tsx` — minimale Detailansicht
  (Plattform, native App-ID, Prozessliste, Session-Anzahl, Executable).
- `application/src/lib/i18n.tsx` — Detailansicht-Labels (DE/EN).
