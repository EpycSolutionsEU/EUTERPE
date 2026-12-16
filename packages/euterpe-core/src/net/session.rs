//! Control-plane server and client for ECP/1.
//!
//! The control plane is a reliable, ordered TCP channel carrying [`Message`]s.
//! It is deliberately independent from the UDP audio plane: a client can pair,
//! enumerate and manipulate a host's mixer without any audio streaming being
//! active, which is a core EUTERPE requirement.

use std::net::SocketAddr;
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::audio::types::{AudioSnapshot, Capabilities};
use crate::error::{EuterpeError, Result};
use crate::host::Host;
use crate::net::protocol::{
    ChannelCommand, Message, PROTOCOL_VERSION, PeerIdentity, decode_payload, encode_frame,
    frame_length,
};

/// Read one length-prefixed control frame.
pub async fn read_frame<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<Message> {
    let mut header = [0u8; 4];
    reader.read_exact(&mut header).await?;
    let length = frame_length(header)?;
    let mut payload = vec![0u8; length as usize];
    reader.read_exact(&mut payload).await?;
    decode_payload(&payload)
}

/// Write one length-prefixed control frame.
pub async fn write_frame<W: AsyncWriteExt + Unpin>(writer: &mut W, message: &Message) -> Result<()> {
    let frame = encode_frame(message)?;
    writer.write_all(&frame).await?;
    writer.flush().await?;
    Ok(())
}

/// Serve the control plane until the listener is cancelled.
pub async fn serve(host: Arc<Host>, listener: TcpListener) -> Result<()> {
    loop {
        let (stream, peer) = listener.accept().await?;
        let host = host.clone();
        tokio::spawn(async move {
            if let Err(err) = handle_connection(host, stream, peer).await {
                tracing::debug!(%peer, "control connection ended: {err}");
            }
        });
    }
}

/// Bind the control plane on `port`, returning the bound address and task handle.
pub async fn start_server(
    host: Arc<Host>,
    port: u16,
) -> Result<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    let addr = listener.local_addr()?;
    let task_host = host.clone();
    let handle = tokio::spawn(async move {
        if let Err(err) = serve(task_host, listener).await {
            tracing::error!("control server stopped: {err}");
        }
    });
    Ok((addr, handle))
}

async fn handle_connection(host: Arc<Host>, mut stream: TcpStream, peer: SocketAddr) -> Result<()> {
    stream.set_nodelay(true).ok();
    let mut authed = false;

    loop {
        let message = match read_frame(&mut stream).await {
            Ok(message) => message,
            // Clean EOF when the peer disconnects.
            Err(EuterpeError::Io(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                return Ok(());
            }
            Err(err) => return Err(err),
        };

        match message {
            Message::Hello {
                protocol_version,
                identity,
                has_token,
                ..
            } => {
                if protocol_version != PROTOCOL_VERSION {
                    write_frame(
                        &mut stream,
                        &Message::Error {
                            code: "version_mismatch".into(),
                            message: format!(
                                "peer protocol {protocol_version}, host protocol {PROTOCOL_VERSION}"
                            ),
                        },
                    )
                    .await?;
                    return Ok(());
                }
                tracing::info!(%peer, device = %identity.device_name, "control peer connected");
                write_frame(
                    &mut stream,
                    &Message::HelloAck {
                        protocol_version: PROTOCOL_VERSION,
                        identity: host.identity(),
                        capabilities: host.capabilities(),
                        pairing_required: !has_token,
                    },
                )
                .await?;
            }
            Message::Authenticate { device_id, token } => {
                let ok = host.pairing().verify_token(&device_id, &token);
                authed = ok;
                write_frame(&mut stream, &Message::Authenticated { ok }).await?;
            }
            Message::PairRequest { pin, device_id } => {
                if host.pairing().verify_pin(&pin) {
                    let token = host.pairing().issue_token(&device_id);
                    authed = true;
                    host.persist_pairing();
                    write_frame(
                        &mut stream,
                        &Message::PairResult {
                            ok: true,
                            token: Some(token),
                            reason: None,
                        },
                    )
                    .await?;
                } else {
                    write_frame(
                        &mut stream,
                        &Message::PairResult {
                            ok: false,
                            token: None,
                            reason: Some("incorrect PIN".into()),
                        },
                    )
                    .await?;
                }
            }
            _ if !authed => {
                write_frame(
                    &mut stream,
                    &Message::Error {
                        code: "unauthorized".into(),
                        message: "pair or authenticate before sending commands".into(),
                    },
                )
                .await?;
            }
            Message::GetSnapshot => {
                let snapshot = host.snapshot()?;
                write_frame(
                    &mut stream,
                    &Message::Snapshot {
                        snapshot: Box::new(snapshot),
                    },
                )
                .await?;
            }
            Message::Command { channel, command } => {
                // Success/failure are counted inside `apply_remote_command`.
                let (ok, error) = match host.apply_remote_command(&channel, &command) {
                    Ok(()) => (true, None),
                    Err(err) => (false, Some(err.to_string())),
                };
                write_frame(
                    &mut stream,
                    &Message::CommandResult {
                        request_id: 0,
                        ok,
                        error,
                    },
                )
                .await?;
            }
            Message::StartStream { .. } | Message::StopStream { .. } => {
                // Stream lifecycle is handled by the audio plane (M3).
                write_frame(
                    &mut stream,
                    &Message::Error {
                        code: "stream_plane_not_enabled".into(),
                        message: "the audio plane is not enabled in this build".into(),
                    },
                )
                .await?;
            }
            Message::Heartbeat { seq, .. } => {
                write_frame(&mut stream, &Message::HeartbeatAck { seq }).await?;
            }
            // Response frames are never sent by a client; ignore them.
            _ => {}
        }
    }
}

/// A connected control-plane client.
pub struct ControlClient {
    stream: TcpStream,
    identity: PeerIdentity,
    host_identity: PeerIdentity,
    token: Option<String>,
}

impl ControlClient {
    /// Connect to a host and complete the version handshake.
    ///
    /// When `token` is present it is presented immediately; otherwise the caller
    /// must call [`ControlClient::pair`] with the PIN shown on the host.
    pub async fn connect(
        addr: SocketAddr,
        identity: PeerIdentity,
        capabilities: Capabilities,
        token: Option<String>,
        timeout: std::time::Duration,
    ) -> Result<Self> {
        let mut stream = tokio::time::timeout(timeout, TcpStream::connect(addr))
            .await
            .map_err(|_| EuterpeError::Network(format!("connect to {addr} timed out")))??;
        stream.set_nodelay(true).ok();

        write_frame(
            &mut stream,
            &Message::Hello {
                protocol_version: PROTOCOL_VERSION,
                identity: identity.clone(),
                capabilities,
                has_token: token.is_some(),
            },
        )
        .await?;

        let host_identity = match read_frame(&mut stream).await? {
            Message::HelloAck { identity, .. } => identity,
            Message::Error { message, .. } => return Err(EuterpeError::Protocol(message)),
            other => {
                return Err(EuterpeError::Protocol(format!(
                    "unexpected handshake reply: {other:?}"
                )));
            }
        };

        let mut client = ControlClient {
            stream,
            identity,
            host_identity,
            token,
        };
        if let Some(token) = client.token.clone() {
            // A rejected token must fail the connection: otherwise the session
            // looks "connected" while every command is answered with
            // `unauthorized`, which is confusing for the user.
            if !client.authenticate(&token).await? {
                return Err(EuterpeError::PermissionDenied(
                    "the host rejected this device's token; pair again with a PIN".into(),
                ));
            }
        }
        Ok(client)
    }

    /// Host identity learned during the handshake.
    pub fn host_identity(&self) -> &PeerIdentity {
        &self.host_identity
    }

    /// Authenticate with a stored token.
    pub async fn authenticate(&mut self, token: &str) -> Result<bool> {
        write_frame(
            &mut self.stream,
            &Message::Authenticate {
                device_id: self.identity.device_id.clone(),
                token: token.to_string(),
            },
        )
        .await?;
        match read_frame(&mut self.stream).await? {
            Message::Authenticated { ok } => Ok(ok),
            other => Err(EuterpeError::Protocol(format!(
                "unexpected auth reply: {other:?}"
            ))),
        }
    }

    /// Pair using a PIN, returning a session token on success.
    pub async fn pair(&mut self, pin: &str) -> Result<String> {
        write_frame(
            &mut self.stream,
            &Message::PairRequest {
                pin: pin.to_string(),
                device_id: self.identity.device_id.clone(),
            },
        )
        .await?;
        match read_frame(&mut self.stream).await? {
            Message::PairResult { ok, token, reason } => {
                if ok {
                    let token = token.unwrap_or_default();
                    self.token = Some(token.clone());
                    Ok(token)
                } else {
                    Err(EuterpeError::PermissionDenied(
                        reason.unwrap_or_else(|| "pairing rejected".into()),
                    ))
                }
            }
            other => Err(EuterpeError::Protocol(format!(
                "unexpected pairing reply: {other:?}"
            ))),
        }
    }

    /// Fetch the host's full audio snapshot.
    pub async fn snapshot(&mut self) -> Result<AudioSnapshot> {
        write_frame(&mut self.stream, &Message::GetSnapshot).await?;
        loop {
            match read_frame(&mut self.stream).await? {
                Message::Snapshot { snapshot } => return Ok(*snapshot),
                Message::Error { code, message } => {
                    return Err(EuterpeError::Protocol(format!("{code}: {message}")));
                }
                _ => continue,
            }
        }
    }

    /// Apply a command to a remote channel.
    pub async fn send_command(&mut self, channel: &str, command: ChannelCommand) -> Result<()> {
        write_frame(
            &mut self.stream,
            &Message::Command {
                channel: channel.to_string(),
                command,
            },
        )
        .await?;
        loop {
            match read_frame(&mut self.stream).await? {
                Message::CommandResult { ok, error, .. } => {
                    return if ok {
                        Ok(())
                    } else {
                        Err(EuterpeError::Backend(
                            error.unwrap_or_else(|| "remote command failed".into()),
                        ))
                    };
                }
                Message::Error { code, message } => {
                    return Err(EuterpeError::Protocol(format!("{code}: {message}")));
                }
                _ => continue,
            }
        }
    }
}
