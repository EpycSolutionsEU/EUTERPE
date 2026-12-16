# AudioRelay — Networking

Summarizes what can be established about AudioRelay 0.27.5 networking from the
confirmed evidence. **The exact wire protocol has NOT been recovered and must
NOT be copied.** EUTERPE defines its own protocol instead.

## What is confirmed

### LAN discovery

- `player_servers_title` = "Servers" — the Player shows a list of discovered
  servers.
- `player_server_not_found` = "No server found" — empty discovery state.
- `server_no_connections` = "No connected device yet" — server-side empty state.
- `server_no_ip_address` = "Found no IP address".

`Inference:` "Servers" that fill automatically imply a **local-network
discovery** mechanism (broadcast/multicast or similar). The transport and
message format for discovery are not evidenced.

### TCP control socket

- `server_client_listener_error` = "Failed to open a TCP socket on port %1$s".
- `server_client_listener_error_description` mentions the port possibly being
  used by another application.

Confirmed: the server opens a **TCP listening socket on a port**, surfaced to
the user on failure. `Inference:` This is a control/connection endpoint for
clients.

`Unknown:` The port number, its configurability, and whether discovery is
separate from this TCP endpoint. `Unknown:` Whether the control channel is TCP
and the audio channel is UDP, or both are multiplexed.

### UDP / RTP transport

Confirmed library markers from the jar string scan:

- `udp` present.
- `rtp` present.
- `protobuf` present.

`Inference:` Real-time audio is carried over **UDP** (lossy, low-latency),
packetized in an **RTP-like** scheme, with metadata/control serialized using
**Protocol Buffers**.

### Quality statistics (network-facing)

Confirmed stat/issue keys imply the receiver measures network conditions:

- `running_stat_issue_pack_loss` = "Packet loss".
- `running_stat_issue_high_pack_loss` = "High packet loss".
- `running_stat_issue_out_of_order` = "Out of order packets".
- `running_stat_issue_high_latency` = "High latency".
- `player_stats_network_latency` = "Max latency",
  `player_stats_average_latency` = "Average".

`Inference:` The player tracks sequence numbers and timing to detect
loss/reordering/latency, consistent with an RTP-style header.

### Reconnection

- `player_connecting_state` = "Connecting…".
- `player_retrying_state` = "Connection lost, reconnecting…".

Confirmed: on connection loss the player retries automatically.

### Connect by address

- `player_connect_by_address_tittle` = "Connect by address".
- `player_connect_by_address_edit_text_label` = "IP address or hostname".
- `player_connect_by_address_edit_text_placeholder` = "192.168.x.x".
- `player_connect_by_address_edit_text_error` = "This address can't be resolved
  by the system, is it valid?".

Confirmed: the player can connect to an explicit **IP address or hostname**,
with client-side resolution and an error on failure.

### Message serialization

- Confirmed marker: `protobuf` (Protocol Buffers) present in the jar scan.

`Inference:` Control/metadata messages are Protocol Buffers-encoded.
`Unknown:` Message schema, field numbers, framing, handshake, and versioning.

### What is absent

Confirmed absent from the string scan: `netty`, `grpc`, `jmdns`; `jain` appears
once (low count). `Inference:` The stack does not appear to use Netty, gRPC, or
JmDNS as its core networking/ discovery libraries. `Unknown:` which specific
UDP/RTP and discovery libraries are used.

## Asset-related networking

- `copy_url_title` = "Manual copy", `copy_url_summary` — a URL the app tries to
  open in a browser (e.g., for instructions/updates).
- `settings_update_*` — the updater performs network requests to check and
  download updates.

`Inference:` HTTP(S) is used for updates and help links; confirmed library
markers include `okhttp` and `ktor`, either of which could serve HTTP requests.
`Unknown:` which HTTP client is used for which purpose.

## Security posture

`Unknown:` Whether the audio/control channel is encrypted or authenticated.
No TLS/DTLS artifact was identified for streaming in the confirmed evidence
(`jdk.crypto.ec` exists in the JVM for general EC/TLS support, likely for
HTTPS). `Unknown:` Any pairing/trust model.

## Explicit boundary for EUTERPE

- The AudioRelay wire protocol is **not recovered** by this research and cannot
  be reproduced from the evidence.
- EUTERPE **must not** attempt to interoperate with or clone AudioRelay's
  protocol, packet layout, discovery format, protobuf schema, or port choices.
- EUTERPE **defines its own protocol** independently (message schema, framing,
  discovery, and transport), designed for its own expanded requirements
  (full-duplex, remote mixer control). See `REIMPLEMENTATION_ROADMAP.md`.

## Confirmed vs inferred summary

| Aspect | Confirmed | Inference | Unknown |
| --- | --- | --- | --- |
| Discovery | "Servers" list, "No server found" | LAN broadcast/multicast | format, port |
| Control socket | TCP listening socket on a port | connection endpoint | port, multiplexing |
| Audio transport | udp/rtp markers | UDP + RTP-like | exact packet format |
| Serialization | protobuf marker | Control messages in protobuf | schema, framing |
| Stats | loss/reorder/latency keys | sequence-number tracking | algorithm |
| Reconnect | "Connection lost, reconnecting…" | automatic retry loop | backoff policy |
| Connect-by-address | IP/hostname field + resolve error | direct TCP/UDP connect | handshake |
