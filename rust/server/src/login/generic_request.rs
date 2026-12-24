//! The login executor's generic requests (`fastrsc.server.login.GenericRequest`).

use crate::model::PlayerId;

/// One of the login executor's generic requests (LoginExecutor.java:49-63), which upstream runs on its login thread
/// in each pass after the saves and before the logins: a bank PIN's check or change. A script asks for one and waits
/// until [`GenericRequest::processed`], a tick at a time, as `Functions` polls `isProcessed()`
/// (Functions.java:887-889, :980-982); what the request decides is on the player by then (its messages, its cache,
/// its `bankpin` attribute).
///
/// `player` is none for a recovery attempt alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericRequest {
    pub player: Option<PlayerId>,
    pub arrival: i64,
    processed: bool,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `BankPinVerifyRequest`: the PIN entered against the one the cache keeps.
    BankPinVerify { pin: String },
    /// `BankPinChangeRequest`: a PIN set (no old one), changed (both) or removed (no new one).
    BankPinChange { old_pin: Option<String>, new_pin: Option<String> },
    /// `PasswordChangeRequest`: the current password, then the new one.
    PasswordChange { old_password: String, new_password: String },
    /// `RecoveryChangeRequest`: five questions and their answers as the packet carried them.
    RecoveryChange { questions: Vec<String>, answers: Vec<String> },
    /// `RecoveryAttemptRequest` from a connection with no player (LoginPacketHandler.java:953-966): the connection's
    /// ordinal, the account, the old and the new password, the five answers.
    RecoveryAttempt { session: u32, username: String, old_password: String, new_password: String, answers: Vec<String> },
}

impl GenericRequest {
    fn new(player: Option<PlayerId>, arrival: i64, kind: Kind) -> GenericRequest {
        GenericRequest { player, arrival, processed: false, kind }
    }

    pub fn bank_pin_verify(player: PlayerId, pin: String, arrival: i64) -> GenericRequest {
        GenericRequest::new(Some(player), arrival, Kind::BankPinVerify { pin })
    }

    pub fn bank_pin_change(
        player: PlayerId,
        old_pin: Option<String>,
        new_pin: Option<String>,
        arrival: i64,
    ) -> GenericRequest {
        GenericRequest::new(Some(player), arrival, Kind::BankPinChange { old_pin, new_pin })
    }

    pub fn password_change(
        player: PlayerId,
        old_password: String,
        new_password: String,
        arrival: i64,
    ) -> GenericRequest {
        GenericRequest::new(Some(player), arrival, Kind::PasswordChange { old_password, new_password })
    }

    pub fn recovery_change(
        player: PlayerId,
        questions: Vec<String>,
        answers: Vec<String>,
        arrival: i64,
    ) -> GenericRequest {
        GenericRequest::new(Some(player), arrival, Kind::RecoveryChange { questions, answers })
    }

    pub fn recovery_attempt(
        session: u32,
        username: String,
        old_password: String,
        new_password: String,
        answers: Vec<String>,
        arrival: i64,
    ) -> GenericRequest {
        GenericRequest::new(
            None,
            arrival,
            Kind::RecoveryAttempt { session, username, old_password, new_password, answers },
        )
    }

    /// `LoginExecutorProcess.isProcessed`: the request has run.
    pub fn processed(&self) -> bool {
        self.processed
    }

    pub fn mark_processed(&mut self) {
        self.processed = true;
    }

    /// The executor's sort key before its shuffle (reference LoginExecutor.java:224-238): "" but for a recovery
    /// attempt.
    pub fn order_key(&self) -> &str {
        match &self.kind {
            Kind::RecoveryAttempt { username, .. } => username,
            _ => "",
        }
    }
}
