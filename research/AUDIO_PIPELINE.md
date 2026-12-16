# AudioRelay — Audio Pipeline

Describes the audio capture → encode → transport → decode → playback path as far
as it can be established from the confirmed evidence. Confirmed facts are taken
from localization strings and library markers; everything else is labeled.

## High-level path (reconstructed)

```
[ Capture ]  -->  [ Effects ]  -->  [ Encode (Opus/Ogg) ]  -->  [ Transport (UDP/RTP) ]
     PortAudio (Inference)          Discussion below              See NETWORKING.md
                                                                        |
[ Playback ] <--  [ Volume boost ] <--  [ Decode ]  <--  [ Jitter buffer / stats ]
     PortAudio (Inference)                                        underflow signals
```

`Inference:` The general shape above is a standard low-latency audio streaming
pipeline consistent with the confirmed statistic keys (latency, buffer, packet
loss, underflow). The exact structure is not observable.

## Capture

Confirmed signals:

- `NSMicrophoneUsageDescription` = "AudioRelay requires your microphone to
  capture your device's audio." — indicates the OS-level permission requirement.
- `server_audio_device_selection_description` = "Select which audio device to
  stream" — the server chooses a capture device.
- `audio_capture_error_access_denied`, `_device_modified`, `_exclusive_mode`,
  `_cpu_usage_exceeded`, `_portaudio_error` — capture failure modes.
- `audio_capture_error_portaudio_error` = "Failed to capture the audio, try to
  refresh the devices".

`Inference:` Desktop capture is implemented with **PortAudio**, since
"portaudio" appears as an audio-capture error identifier. The library string
scan reports `coreaudio` present (macOS backend) and `NAudio` present with a low
count (Windows backend), consistent with PortAudio's host-API backends.

Confirmed Windows-specific behavior (device name/error strings):

- Exclusive mode conflict handling (`audio_capture_error_exclusive_mode`).
- Channel-count / audio-enhancement guidance for CPU overload
  (`audio_capture_error_cpu_usage_exceeded`).

`Inference:` On Windows the backend is WASAPI (shared/exclusive modes), which is
what those error strings describe. The inspected macOS build does not evidence
WASAPI directly.

### EventSync and continuous capture

Confirmed settings and descriptions:

- `settings_advanced_event_sync_title` = "Enable EventSync" — described as
  improving audio capture latency; recommended to stay on unless issues occur.
- `settings_advanced_play_silence_during_capture_title` = "Enable continuous
  audio capture" — described as preventing glitches after periods of silence.

`Inference:` "EventSync" implies an event-driven capture loop (e.g., waiting on
audio-device events rather than fixed polling), improving capture latency.
`Inference:` "Continuous audio capture" likely reference-plays digital silence
into the capture path so the OS keeps the stream "hot," avoiding startup
glitches after idle periods. The exact mechanism is unverified.

## Effects

Confirmed effect keys (applied to captured audio, mic-oriented):

- `mic_noise_suppression_title` = "Noise suppression (RNNoise)".
- `automatic_gain_control_effect` = "Automatic gain control".
- `echo_cancellation_effect` = "Echo cancellation".
- `system_audio_effects_title` = "Effects provided by your device".
- `audio_effects_description` = "Effects provided by the app".

`Inference:` "Audio effects" are app-provided DSP (RNNoise noise suppression,
AGC, echo cancellation), distinct from "system audio effects" provided by the OS.
`Inference:` RNNoise is the specific noise-suppression engine named in the UI.

Confirmed constraint: `mic_mode_is_required` — effects require selecting a mode
(`switch_to_mic_mode_action`).

## Encode / decode

Confirmed strings:

- `opus_encoder_error_title` = "Can't use Opus compression".
- `opus_encoder_error_solution_disable_compression` = "If possible, disable
  audio compression in the app's settings".

Confirmed library markers from the jar string scan: `opus` present, `ogg`
present; `libopus` = 0 (no literal `libopus` substring), `flac`/`vorbis`/`speex`
absent.

`Inference:` Audio is compressed with **Opus** and wrapped in an **Ogg**
container. The presence of both `opus` and `ogg` markers and the absence of
competing codecs supports this.

`Unknown:` Specific Opus configuration (bitrate, frame size, complexity,
in-band FEC, DTX, channel mapping). These are runtime values not derivable from
the inspected artifacts.

`Unknown:` Whether an uncompressed/PCM fallback path exists when compression is
disabled. The UI string says compression can be disabled, implying a fallback,
but the format is not evidenced.

## Transport

Confirmed statistics imply networked delivery with loss/latency handling:

- `running_stat_issue_pack_loss`, `running_stat_issue_high_pack_loss`,
  `running_stat_issue_out_of_order`, `running_stat_issue_high_latency`.
- Player buffer and latency stats (`player_stats_audio_buffer_title`,
  `player_stats_network_latency`).

Confirmed library markers: `udp`, `rtp`, `protobuf` present.

Details are in `NETWORKING.md`. In summary: `Inference:` audio is carried over
**UDP**, with **RTP**-like packetization, and control/metadata messages are
serialized with **Protocol Buffers**.

## Jitter buffer and playback

Confirmed:

- `player_stats_audio_buffer_title` = "Buffer".
- `player_stats_average_latency` = "Average", `player_stats_max_latency` = "Max",
  `running_stat_issue_audio_underflow` = "Missed audio (underflow)".
- `volume_boost_title` / `volume_boost_gain` / `decibels` with clipping warning.
- `player_select_audio_device` = "Select where to play the received audio".
- `player_audio_device_not_found`, `player_audio_device_play_failed`.

`Inference:` The player uses a **jitter buffer** (its size surfaced as "Buffer")
that trades latency against resilience; underflow means the buffer ran dry,
surfaced as "Missed audio (underflow)". Average and max latency are computed
from delivered packets.

`Inference:` Playback is also via **PortAudio** (same audio I/O layer as
capture).

## Confirmed vs inferred summary

| Stage | Confirmed | Inference | Unknown |
| --- | --- | --- | --- |
| Capture | mic permission, device selection, error modes, "portaudio" string | PortAudio library; CoreAudio/WASAPI backends | thread model, buffer sizes |
| Effects | RNNoise, AGC, echo cancel keys; mic-mode gating | app DSP vs OS effects | DSP parameters |
| Encode | Opus error + disable option; opus/ogg markers | Opus in Ogg | bitrate, frame size, FEC, DTX |
| Transport | loss/latency/order stats; udp/rtp/protobuf markers | UDP + RTP-like + protobuf | exact wire format |
| Buffer/play | buffer/latency/underflow keys; playback device selection | jitter buffer + PortAudio | buffer algorithm, size |
| Boost | Gain dB + clipping warning | post-decode gain stage | gain range/limits |

## Notes for EUTERPE

EUTERPE must implement an equivalent pipeline with its own components. It must
not copy AudioRelay's Opus settings, packet format, or effect configuration,
none of which are recoverable here anyway. See `REIMPLEMENTATION_ROADMAP.md`.
