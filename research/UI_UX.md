# AudioRelay — UI / UX

Describes the user interface structure of AudioRelay 0.27.5 as evidenced by the
English localization bundle and Compose/Skiko artifacts. All UI text quoted is
from `localization/comazefswaudioconnectresources_mokoBundle.properties`
(summarized; not reproduced in bulk).

## Technology

Confirmed: the desktop UI is rendered via Skiko (`libskiko-macos-arm64.dylib`,
`libskiko-macos-x64.dylib` inside the jar).

`Inference:` The UI is built with **Compose Multiplatform** (declarative Kotlin
UI), consistent with a Kotlin Multiplatform codebase and `java.desktop` in the
bundled runtime.

## Top-level navigation

Confirmed screens:

| Screen | Key | Purpose |
| --- | --- | --- |
| Server | `server_title` | Send audio from this device |
| Player | `player_title` | Receive audio from another device |
| Settings | `settings_title` | Configuration |
| Logs | `error_logs_title`, `settings_logs_title` | View/open logs |

Confirmed help/description text: Server = "Send audio from this device to
another"; Player = "Receive the audio of another device".

## Help cards

Confirmed (`help_*` keys):

- Per-mode help with an "Instructions" button (`help_instructions_button`) and
  dismiss hint (`help_dismiss_button_hint`).
- Use-case cards: Send audio, Send mic input, Receive audio, Receive mic input.
- Virtual audio device hints: "A virtual audio device is necessary" /
  "…could be necessary" (`help_virtual_audio_device_necessary`,
  `help_virtual_audio_device_maybe_necessary`).

`Inference:` Help is presented as dismissible **cards** within each mode.

## Player screen

Confirmed elements:

- **Connect by address**: title, an "IP address or hostname" field (placeholder
  `192.168.x.x`), and a **Connect** button; resolution error message.
- **Servers** list with empty state "No server found".
- **Connection** area with states "Connecting…" and
  "Connection lost, reconnecting…", a Disconnect action
  (`player_disconnect_accessibility_description`).
- **Stats** panel: network latency ("Max latency"), audio **Buffer**, **Latency**
  with **Average** and **Max**, plus issue flags (packet loss, high packet loss,
  out-of-order, high latency, underflow).
- **Mode** selector for output: **Mic** ("Use your phone's mic") vs **Playback**
  ("Listen to another device"), with **Virtual mic** and driver guidance.
- Player settings / audio device selection ("Select where to play the received
  audio"), with device-not-found and playback-failed errors.

## Server screen

Confirmed elements:

- **Connections** list, empty state "No connected device yet".
- **Stats** panel: **Capture latency**, "No sound detected".
- Audio device selection: "Select which audio device to stream".
- Multi-device prompt: "Need to connect multiple devices?" →
  "Multi-device requires premium".
- Errors surfaced: "Failed to open a TCP socket on port %s", "Failed to load
  your audio devices".

## Audio effects UI

Confirmed:

- **Audio effects** ("Effects provided by the app") vs **System audio effects**
  ("Effects provided by your device").
- Noise suppression (RNNoise), Automatic gain control, Echo cancellation.
- Effects gated by mic mode (`mic_mode_is_required`, "Select %s").

## Volume boost

Confirmed: **Volume boost** with a **Gain** value in dB and a clipping warning
("Can cause clipping if too high").

## Settings screen

Confirmed sections:

| Section | Key | Items |
| --- | --- | --- |
| Startup | `settings_startup_title` | Launch on startup, Start minimized (tray only) |
| Update | `settings_update_title` | Check / Retry / Download / Install / Changelog, states |
| Display | `settings_display_title` | Device name, Dark theme, Language, Minimize window |
| Error reporting | `settings_error_reporting_title` | Anonymous report toggle |
| Advanced settings | `settings_advanced_title` | Enable EventSync, Enable continuous audio capture |
| About | `settings_about_title` | Version |
| Premium | `settings_premium_multiple_device_title` | Multi-device streaming |
| Translations | `settings_translations_title` | Help translate |
| Open source licenses | `settings_open_source_licenses_title` | Desktop + mobile OSS |
| Translators | `settings_translators_title` | Contributor list |
| Privacy policy | `settings_privacy_policy_title` | Link |
| Logs | `settings_logs_title` | Open logs folder |

## Premium locks

Confirmed: `premium_feature_locked` = "Premium",
`accessibility_feature_requires_premium` = "Feature requires premium". These are
shown as lock indicators on premium-gated features (e.g., multi-device
streaming).

## Tray and window behavior

Confirmed tray items: **Show**, **Hide**, **Quit** (`tray_menu_item_*`).
Confirmed window behavior: "Minimize the window instead of closing the
application" (`settings_display_minimize_window_title`) and "Only show a tray
icon on computer startup" (`settings_startup_start_minimized_switch_button_description`).

`Inference:` Closing the window minimizes to the tray rather than quitting when
that option is enabled.

## Theming and language

Confirmed:

- **Dark theme** toggle (`settings_display_dark_theme_title`).
- **Language** selection with "System language" default
  (`language_system_default`).
- ~30 translated languages plus placeholder locales, via moko-resources
  `localization/*.properties` (ar, cs, de, es, fa, fr, hu, in, it, ja, ko, nl,
  nn, pl, pt-rBR, ro, ru, sk, sl, th, tr, uk, vi, zh-rCN, zh-rTW, and more).
- Plurals bundle with `hours_ago` / `minutes_ago` (used in the UI, e.g., error
  timestamps react to "…ago").

## Accessibility

Confirmed accessibility strings exist for many elements: back navigation, device
icons (Windows/Linux/macOS/iOS/Android/Android TV), refresh devices, disconnect,
open URL, open logs, premium requirement. `Inference:` the team invested in
accessibility labels for Compose components.

## Notes for EUTERPE

EUTERPE targets the same screen taxonomy (Server / Player / Settings / Logs) so
users can transition, but implements it in **React** with an original design.
EUTERPE adds a **local mixer** and **remote mixer control** UI not present in
the observed AudioRelay screens (see `REIMPLEMENTATION_ROADMAP.md`).
