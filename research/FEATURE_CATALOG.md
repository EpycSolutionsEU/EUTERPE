# AudioRelay — Feature Catalog

Enumerates every feature evidenced by the confirmed data for AudioRelay 0.27.5.
Each entry is tagged:

- **Confirmed** — directly evidenced by a resource key/string, `Info.plist`,
  `codesign`, or the configuration files, without needing an assumption.
- **Inference** — a reasonable deduction from confirmed artifacts, stated as an
  assumption.
- **Unknown** — not determinable from the evidence.

## Modes and navigation

| Feature | Status | Evidence |
| --- | --- | --- |
| Server mode (send audio) | Confirmed | `server_title`, `help_server_description` |
| Player mode (receive audio) | Confirmed | `player_title`, `help_player_description` |
| Settings screen | Confirmed | `settings_title` |
| Logs screen | Confirmed | `error_logs_title`, `settings_logs_title` |
| Help cards per mode | Confirmed | `help_*`, `player_settings_title` |

## Discovery and connection

| Feature | Status | Evidence |
| --- | --- | --- |
| LAN server discovery list | Confirmed | `player_servers_title`, `player_server_not_found` ("No server found") |
| Connect by address (IP/hostname) | Confirmed | `player_connect_by_address_*`, placeholder `192.168.x.x` |
| Address resolution error | Confirmed | `player_connect_by_address_edit_text_error` |
| TCP control socket with configurable port | Confirmed | `server_client_listener_error` ("Failed to open a TCP socket on port %s") |
| Automatic reconnection | Confirmed | `player_retrying_state` ("Connection lost, reconnecting…") |
| Connecting state | Confirmed | `player_connecting_state` ("Connecting…") |
| No connected device state | Confirmed | `server_no_connections` ("No connected device yet") |

`Inference:` Discovery is a LAN broadcast/multicast mechanism; the exact
protocol is not recovered (see `NETWORKING.md`).

## Streaming statistics

| Feature | Status | Evidence |
| --- | --- | --- |
| Byte counters (B/KB/MB/GB) | Confirmed | `running_stats_bytes`…`_gigabytes` |
| Time counters (s/ms) | Confirmed | `running_stats_seconds`, `running_stats_milliseconds` |
| High packet loss indicator | Confirmed | `running_stat_issue_high_pack_loss` |
| Packet loss indicator | Confirmed | `running_stat_issue_pack_loss` |
| Out-of-order packets indicator | Confirmed | `running_stat_issue_out_of_order` |
| High latency indicator | Confirmed | `running_stat_issue_high_latency` |
| Audio underflow indicator | Confirmed | `running_stat_issue_audio_underflow` |
| Server capture latency stat | Confirmed | `server_capture_latency` |
| Server "No sound detected" | Confirmed | `server_no_sound_detected` |
| Player max/average/buffer/latency stats | Confirmed | `player_stats_network_latency`, `player_stats_average_latency`, `player_stats_max_latency`, `player_stats_audio_buffer_title`, `player_stats_latency_title` |

## Audio processing

| Feature | Status | Evidence |
| --- | --- | --- |
| Volume boost with Gain (dB) + clipping warning | Confirmed | `volume_boost_title`, `volume_boost_gain`, `decibels` |
| Noise suppression (RNNoise) | Confirmed | `mic_noise_suppression_title` |
| Automatic gain control | Confirmed | `automatic_gain_control_effect` |
| Echo cancellation | Confirmed | `echo_cancellation_effect` |
| System audio effects | Confirmed | `system_audio_effects_title` |
| Effects require mic mode | Confirmed | `mic_mode_is_required` |
| Opus compression with disable fallback | Confirmed | `opus_encoder_error_title`, `opus_encoder_error_solution_disable_compression` |
| EventSync (capture latency improvement) | Confirmed | `settings_advanced_event_sync_title` |
| Continuous audio capture (play silence) | Confirmed | `settings_advanced_play_silence_during_capture_title` |

## Audio devices

| Feature | Status | Evidence |
| --- | --- | --- |
| Output devices list | Confirmed | `audio_device_selection_output_devices_title` |
| Input devices list | Confirmed | `audio_device_selection_input_devices_title` |
| System default selection | Confirmed | `audio_device_selection_system_default` |
| Refresh devices | Confirmed | `audio_device_selection_refresh_button_accessibility_description` |
| Access-denied error | Confirmed | `audio_capture_error_access_denied` |
| Device-modified error | Confirmed | `audio_capture_error_device_modified` |
| Exclusive-mode error | Confirmed | `audio_capture_error_exclusive_mode` |
| CPU-usage-exceeded error | Confirmed | `audio_capture_error_cpu_usage_exceeded` |
| PortAudio error | Confirmed | `audio_capture_error_portaudio_error` |
| No audio device state | Confirmed | `no_audio_device_issue_1`, `audio_device_selection_empty` |
| Select where received audio plays | Confirmed | `player_select_audio_device` |

## Virtual microphone (Windows)

| Feature | Status | Evidence |
| --- | --- | --- |
| Virtual mic output mode | Confirmed | `player_output_mic_virtual_title`, `player_output_mode_title` |
| Mic mode ("Use your phone's mic") | Confirmed | `player_output_mic_title`, `player_output_mic_description` |
| Playback mode ("Listen to another device") | Confirmed | `player_output_playback_title` |
| Requires Windows 10 | Confirmed | `player_output_mic_error_driver_requires_windows_10` |
| Driver not installed / can't verify | Confirmed | `player_output_mic_error_driver_not_installed`, `player_output_mic_error_driver_cant_check` |
| Set as default input or pick in apps | Confirmed | `player_output_mic_set_default`, `player_output_mic_select_in_apps` |

## Premium / monetization

| Feature | Status | Evidence |
| --- | --- | --- |
| Multi-device streaming requires premium | Confirmed | `server_multi_devices_requires_premium`, `settings_premium_multiple_device_title` |
| Premium-locked indicators | Confirmed | `premium_feature_locked`, `accessibility_feature_requires_premium` |
| Unlock via mobile app | Confirmed | `settings_premium_multiple_device_description_if_not_premium` |

`Unknown:` Payment/billing and entitlement verification mechanism.

## Desktop integration

| Feature | Status | Evidence |
| --- | --- | --- |
| Tray menu Show/Hide/Quit | Confirmed | `tray_menu_item_show_window`, `tray_menu_item_hide_window`, `tray_menu_item_quit` |
| Launch on startup | Confirmed | `settings_startup_launch_switch_button` |
| Start minimized (tray only) | Confirmed | `settings_startup_start_minimized_switch_button` |
| Minimize-to-tray on close | Confirmed | `settings_display_minimize_window_title` |
| Open logs folder | Confirmed | `settings_logs_open_button`, `open_logs_accessibility_description` |

## Theming, language, updates

| Feature | Status | Evidence |
| --- | --- | --- |
| Dark theme toggle | Confirmed | `settings_display_dark_theme_title` |
| Language selection | Confirmed | `settings_display_language_title`, `language_system_default` |
| Device name (shown to others) | Confirmed | `settings_display_device_name_title` |
| Update check/retry/download/install/changelog | Confirmed | `settings_update_*`, `update_*` |
| Error reporting toggle (Sentry) | Confirmed | `settings_error_reporting_title`, Sentry artifacts |
| About / version / licenses / translators / privacy | Confirmed | `settings_about_*`, `settings_open_source_licenses_*`, `settings_translators_*`, `settings_privacy_policy_title` |
| 30+ UI languages | Confirmed | `localization/*.properties` locale variants |

## Platform coverage

| Feature | Status | Evidence |
| --- | --- | --- |
| Device icons for Windows/Linux/macOS/iOS/Android/Android TV | Confirmed | `icon_*_accessibility_description` |

`Inference:` AudioRelay ships desktop + mobile apps (Kotlin Multiplatform);
the inspected macOS .app is the desktop arm64 build.
