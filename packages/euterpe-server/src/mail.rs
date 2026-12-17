//! E-mail transport abstraction.
//!
//! EUTERPE never silently drops verification or password-reset mail. If no
//! transport is configured the message (including the one-time token) is written
//! to the server log and the API reports `delivered = false`, so an operator can
//! either complete the flow manually or wire up a real transport.

/// Where a message ended up.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailStatus {
    /// Whether a real transport is configured.
    pub configured: bool,
    /// Transport id (`console` when unconfigured).
    pub transport: String,
    /// Operator-facing explanation.
    pub note: String,
}

/// Sends transactional e-mail.
pub trait Mailer: Send + Sync {
    /// Current transport status.
    fn status(&self) -> MailStatus;
    /// Attempt delivery. Returns whether the message was actually sent.
    fn send(&self, to: &str, subject: &str, body: &str) -> bool;
}

/// The default transport: writes to the log instead of sending.
///
/// This is deliberate. Rather than pretending a verification mail was delivered,
/// the backend surfaces the token through the log (and, in development mode,
/// through the API) so the account flow is still testable end-to-end.
pub struct ConsoleMailer;

impl Mailer for ConsoleMailer {
    fn status(&self) -> MailStatus {
        MailStatus {
            configured: false,
            transport: "console".into(),
            note: "No SMTP transport is configured. Verification and password-reset \
                   messages are written to the server log instead of being sent."
                .into(),
        }
    }

    fn send(&self, to: &str, subject: &str, body: &str) -> bool {
        tracing::info!(
            target: "euterpe_server::mail",
            to = %to,
            subject = %subject,
            "\n----- EUTERPE message (console transport) -----\n{body}\n----- end -----"
        );
        false
    }
}
