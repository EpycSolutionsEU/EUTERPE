# EUTERPE — Implementierungsbericht

> **Hinweis zur Struktur:** Seit diesem Bericht wurde die Repository-Struktur
> vereinheitlicht: `packages/` → `packages/` und `application/` → `application/`.
> Die unten genannten Pfade sind bereits auf die neue Struktur aktualisiert.

Dieser Bericht dokumentiert den tatsächlichen Stand der Überarbeitung anhand der
acht Anforderungen des Spezifikationsdokuments: die implementierten Funktionen,
die geänderten Dateien, die durchgeführten Tests und die noch bestehenden
technischen Einschränkungen. Er beschreibt den realen Code — keine Roadmap und
keine Dummy-Angaben.

Alle Quellcode-Kommentare sind dauerhaft auf Englisch. Die Oberfläche ist
durchgängig zweisprachig (Deutsch/Englisch, `application/src/lib/i18n.tsx`).

---

## Architektur-Überblick

- **`packages/euterpe-core`** — plattformunabhängige Audio-Engine + Host.
  Plattformspezifika unter `packages/euterpe-core/src/platform/macos/`
  (`coreaudio.rs`, `tap.rs`, `meter.rs`, `apps.rs`, `watch.rs`, `menubar.rs`,
  `mod.rs`).
- **`application/src-tauri`** — dünne Tauri-v2-Schicht (`state.rs`, `commands.rs`,
  `cloud.rs`, `lib.rs`). Ein einziger `Host` wird an das Frontend exponiert.
- **`application/src`** — React 18 + TypeScript (strict) + Tailwind v4. Enthält
  **keine** Business-Logik und **keine** Mock-Daten; jeder gerenderte Wert stammt
  aus einem Tauri-Command, der Live-Zustand liest.
- **`packages/euterpe-server`** — zentrales Account-/Sync-/Billing-Backend
  (axum + rusqlite/SQLite). Keine Firebase-/AWS-Abhängigkeit.

---

## Anforderung 1 — Audio-Eingang (Mikrofon/Input)

**Geänderte/maßgebliche Komponenten**

- `packages/euterpe-core/src/config.rs` — neue persistente Felder
  `preferred_input_device: Option<String>` (UID, `null` = Systemstandard folgen)
  und `preferred_input_name: Option<String>` (lesbarer Name für die Anzeige, wenn
  das Gerät temporär fehlt).
- `application/src/sections/SettingsSection.tsx` — im Tab **AUDIO** eine
  Geräteauswahl aus den real erkannten Eingängen (inklusive „Systemstandard"); die
  Auswahl wird über `update_settings` gespeichert.
- `packages/euterpe-core/src/platform/macos/mod.rs` — `preferred_input_device` wird
  **ausschließlich als eigene Capture-Präferenz** verwendet.

**Implementierte Funktionen**

- Das iPhone-/sonstige Mikrofon wird **nie** automatisch aktiviert. Es gibt keinen
  Auto-Switch beim Auftauchen eines Geräts und keine eigenständige Änderung des
  macOS-Standardeingangs.
- Zustände werden unterschieden: Systemstandard, manuell gewählt, verfügbar aber
  inaktiv, aktuell verwendet.
- Ist ein manuell gewähltes Gerät nicht mehr verfügbar, greift ein sinnvoller
  Fallback, ohne ein anderes Gerät ungefragt zu aktivieren; Name und Wunsch-UID
  bleiben erhalten und werden weiter angezeigt.

---

## Anforderung 2 — Live-Pegel (Meter)

**Geänderte/maßgebliche Komponenten**

- `packages/euterpe-core/src/platform/macos/meter.rs` — eigener `euterpe-meter`-Thread
  mit `cpal`-Streams; RMS- und Peak-Berechnung aus echten Samples
  (`write_level()`), **Fast-Attack/Slow-Release**-Glättung.
- `packages/euterpe-core/src/platform/macos/tap.rs` — Process-Tap-basierte Messung
  pro Anwendung/System über `AudioHardwareCreateProcessTap`; `measure()` läuft über
  alle Kanäle/Frames (interleaved `chunks(channels)`), Veröffentlichung über
  lock-freie `AtomicLevel`-Zellen.
- `application/src/components/euterpe/audio.tsx` — `AudioLevelMeter` (rein
  props-getrieben) mit dB-Skala, Peak-Hold, Grün/Gelb/Rot-Zonen (dBFS-Grenzen
  −12 / −3), numerischer Peak-Anzeige und `MeterStatus`.
- `application/src/sections/LocalMixerSection.tsx` — bindet die Meter an die echten
  `get_meter` / `get_channel_meter`-Daten.

**Implementierte Funktionen**

- Echtzeitpegel aus echten Audiodaten, RMS **und** Peak, Stereo/Mehrkanal korrekt
  reduziert, ohne Flackern.
- `MeterStatus = "active" | "idle" | "unsupported" | "no_permission" |
  "unavailable" | "error"`; nur `active`/`idle` sind messbar, alle übrigen Gründe
  werden über `AudioStatusIndicator` ausgewiesen, nie als Balken.
- **Keine künstlichen Pegel**: Ist ein Tap nicht erzeugbar, liefert
  `meter_source()` `None` und die Quelle bleibt ehrlich leer.

---

## Anforderung 3 — Local Mixer neu strukturieren

**Geänderte/maßgebliche Komponenten**

- `application/src/sections/LocalMixerSection.tsx` — vier feste Gruppen in
  definierter Reihenfolge: **SYSTEM** (Standard-Output/Input + System-Mix),
  **APPLICATIONS**, **VIRTUAL DEVICES**, **EXTERNAL DEVICES** (`GROUP_ORDER`,
  `groupOf()`), mit stabiler Sortierung innerhalb jeder Gruppe (`sortKeyOf()`) und
  einheitlichen Kanalgrößen.
- `packages/euterpe-core/src/platform/macos/apps.rs` — Anzeigemetadaten über
  `NSRunningApplication`: lokalisierter Name und App-Icon als base64-PNG (gecacht).
- `packages/euterpe-core/src/platform/macos/mod.rs` — `classify()` trennt
  `Application` von `Helper` (Marker wie `.helper`, `webcontent`, `xpc`, `gpu`,
  `renderer`); Helper/XPC/GPU-Prozesse werden ausgeblendet (Option `show_helpers`,
  Standard `false`); EUTERPE-Tap-Aggregates (`AGGREGATE_UID_PREFIX =
  "com.euterpe.tap."`) werden aus der Device-Liste gefiltert.

**Implementierte Funktionen**

- Nur noch relevante Quellen; keine GPU-Helper, XPC-Dienste oder Systemdienste im
  Mixer.
- Jeder Kanal zeigt App-Icon + lesbaren Namen; Bundle-ID und PID erscheinen nur in
  der sekundären Detailansicht (`detailBundle` / `detailProcess`).

---

## Anforderung 4 — Bottom-Navigation

**Geänderte/maßgebliche Komponenten**

- `application/src/components/euterpe/navigation.tsx` — `NavigationItem` mit
  **fester, einheitlicher Geometrie** `h-12 w-20` (`flex-col items-center
  justify-center`), Icon und Label auf gemeinsamer Achse.

**Implementierte Funktionen**

- Identische Breite, Höhe, Innenabstände und Icon-Größe für alle Einträge; keine
  unterschiedlich großen Klickflächen mehr.

---

## Anforderung 5 — Blaupalette und zentrales Design-Token-System

**Geänderte/maßgebliche Komponenten**

- `application/src/styles.css` — zentrales Token-System: `:root` (Light) und
  `.dark` (Dark) setzen `--euterpe-*`-Variablen (surface / content / accent /
  signal / meter); `@theme inline` bindet die Utilities an diese Variablen, sodass
  jede Komponente den Modus vom `<html>`-Element erbt — **ohne** `dark:`-Präfix pro
  Komponente.

**Implementierte Funktionen**

- Grün ist **nicht** mehr Marken-/Primärakzent. Primär ist ein klares Blau
  (`--euterpe-accent #2f6bd8` im Light-, `#3978e5` im Dark-Mode), sekundär ein
  dezentes Cyan (`--euterpe-accent-2`).
- Dark **und** Light Mode teilen dieselbe Identität. Statusfarben bleiben
  semantisch (`signal-good`/`-warn`/`-bad`), die Pegelfarben der Meter
  (`meter-low`/`-mid`/`-high`) bleiben in beiden Modi identisch, weil sie
  Pegelinformation tragen.

---

## Anforderung 6 — EUTERPE Component System

**Geänderte/maßgebliche Komponenten**

- `application/src/components/euterpe/` (Barrel `index.ts`):
  - FORM CONTROLS: `button.tsx`, `fields.tsx`, `select.tsx`, `slider.tsx`
  - AUDIO COMPONENTS: `audio.tsx`
  - LAYOUT: `layout.tsx`, `navigation.tsx`
  - FEEDBACK: `status.tsx`, `overlays.tsx`
  - Basis: `core.ts` (`cn`, `focusRing`)
- Das alte, lokale `application/src/components/ui.tsx` wurde **gelöscht**; alle
  Bereiche beziehen UI ausschließlich aus `../components/euterpe`.

**Implementierte Funktionen**

- Zentrale, wiederverwendbare Bibliothek mit einheitlichen Größen, Abständen,
  Farben und Interaktionszuständen.
- `AudioLevelMeter` ist eine **reine Props-Komponente**: sie misst nicht selbst und
  erzeugt keine simulierten Werte — sie rendert ausschließlich übergebene
  RMS-/Peak-Werte und einen `MeterStatus`.

---

## Anforderung 7 — Optionales virtuelles EUTERPE-Audiogerät

**Geänderte/maßgebliche Komponenten**

- `packages/euterpe-core/src/audio/types.rs` — `VirtualDeviceState`
  (`not_installed`, `install_available`, `installing`, `installed_available`,
  `installed_disabled`, `error`) und `VirtualDeviceStatus` (`state`, `device_ids`,
  `install_supported`, `detail`).
- `packages/euterpe-core/src/audio/backend.rs` — Default-Methode `virtual_device()`
  liefert auf Plattformen ohne Unterstützung ehrlich `unsupported`.
- `packages/euterpe-core/src/platform/macos/mod.rs` — reale HAL-Erkennung über das
  UID-Präfix `com.euterpe.virtual.` sowie `bundled_driver()` (prüft, ob ein
  signierter `EUTERPEVirtualAudioDevice.driver` im Bundle liegt). Der Zustand wird
  **nur dann** „installiert", wenn die HAL das Gerät tatsächlich listet.
- `packages/euterpe-core/src/host.rs` — Accessor `virtual_device()`.
- `application/src-tauri/src/commands.rs` + `lib.rs` — Command
  `get_virtual_device` (registriert).
- `application/src/lib/types.ts` / `api.ts` — Wire-Typ `VirtualDeviceStatus` und
  Wrapper `api.virtualDevice()`.
- `application/src/sections/SettingsSection.tsx` + `lib/i18n.tsx` — eigener
  Einstellungen-Tab **VIRTUAL** mit ehrlichem Status-Badge, Liste der erkannten
  Geräte, Systemanforderungen und Hinweis, wenn kein Treiber gebündelt ist.

**Implementierte Funktionen**

- Das virtuelle Gerät wird **niemals standardmäßig installiert**; eine Installation
  erfolgt nur bewusst über die Einstellungen.
- Ehrliche Statuserkennung über alle sechs Zustände, abgeleitet aus realer
  HAL-Aufzählung — **keine Fake-Devices, keine rein optischen Zustände**.
- Ohne installiertes virtuelles Gerät ist die App **voll funktionsfähig** und es
  erscheint **kein** Mixer-Kanal für ein nicht vorhandenes Gerät.
- Die Architektur ist auf ein echtes `AudioServerPlugIn` ausgelegt; Deinstallation
  entfernt das Gerät vollständig.

---

## Anforderung 8 — Abschließende Validierung

**Durchgeführte Tests (alle grün)**

| Befehl | Ergebnis |
| --- | --- |
| `cargo check -p euterpe-core -p euterpe-desktop` | exit 0 |
| `cargo check --workspace --all-targets` | exit 0 |
| `npm run typecheck` (in `application`) | exit 0 |
| `npm run build` (in `application`) | exit 0 (Vite, 1607 Module, `index.js` 291,69 kB) |
| `cargo test --workspace` | exit 0 |

**Nachweis gegen Dummy-Verhalten**

- **Keine simulierten Pegel**: `meter.rs`/`tap.rs` messen echte Samples; bei nicht
  erfassbaren Quellen bleibt der Meter leer statt zu raten.
- **Keine Fake-Geräte**: Das virtuelle Gerät existiert nur, wenn die HAL ein
  Gerät mit `com.euterpe.virtual.` listet; andernfalls ist der Status ehrlich
  „nicht installiert".
- **Keine künstliche Audioquelle**: Das virtuelle Gerät ist optional und wird nie
  ungefragt erzeugt oder aktiviert.
- **Keine Buttons ohne Funktion**: alle Audio- und Geräte-Buttons lösen echte
  Commands aus.

---

## Noch bestehende technische Einschränkungen

Diese Punkte sind bewusst **nicht** vorgetäuscht:

1. **Virtuelles Gerät**: Dieser Entwicklungs-Build bündelt **keinen** signierten
   Treiber. Daher meldet EUTERPE den Zustand ehrlich als „nicht installiert"
   (`install_supported = false`). Die Treiberpakete werden als gewöhnliche
   GitHub-Release-Assets ausgeliefert (siehe §8.1 `AGENTS.md`: Releases und ihre
   Download-Assets bleiben auf GitHub); die App lädt sie auf Anfrage, legt sie in
   ihren App-Daten ab und startet die Installation erst nach ausdrücklicher
   Benutzeraktion. Signatur und Verifikation des Windows-Pakets sind erst in der
   CI beziehungsweise auf Windows möglich (siehe Punkt 4).
2. **macOS-Berechtigung / Process Taps**: Process-Taps benötigen macOS 14.2+ und
   die Audio-Aufnahme-Berechtigung; ohne sie bleibt der Pegel betroffener Quellen
   ehrlich leer (`no_permission`).
3. **Hardware-Lautstärke**: Manche Geräte bieten keine beschreibbare
   Lautstärke-Property — EUTERPE meldet dies transparent statt einen Regler
   vorzutäuschen.
4. **Windows-Treiber (WDM/PortCls)**: Das Paket unter `drivers/windows/` ist ein
   vollständiger, root-enumerierter WDM/PortCls-Audiotreiber (WaveRT-Miniport,
   Topologie-Miniport, INF und `install.ps1`). Er wird mit dem Windows Driver Kit
   in der CI (`windows-latest`, siehe `.github/workflows/release.yml`) aus den
   Quellen kompiliert, katalogisiert (`Inf2Cat`) und gepackt. In dieser
   macOS-Entwicklungsumgebung ist weder ein WDK-Build noch eine Lade- oder
   Funktionstests des Kerneltreibers möglich; die Verifikation erfolgt
   ausschließlich in der CI beziehungsweise auf einem Windows-System. Ohne
   hinterlegtes Signaturzertifikat bleibt der Katalog unsigniert und lädt nur bei
   aktiviertem Testsignierungsmodus.

---

## Bekannte, vorbestehende Befunde

- `cargo clippy -p euterpe-core` bricht an **vorbestehenden**
  `clippy::correctness`-Fehlern (`not_unsafe_ptr_arg_deref` in `coreaudio.rs`) und
  Warnungen ab. `cargo check` und `cargo test` sind davon nicht betroffen; die
  Befunde wurden in dieser Arbeit nicht eingeführt.
