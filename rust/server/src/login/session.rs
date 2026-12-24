//! A connection's state on the game thread.

use crate::model::PlayerId;
use crate::net::{Connection, Frame};
use std::collections::VecDeque;

/// What waits on a session in arrival order: a packet, or the mark that its session id timer ran.
pub enum Waiting {
    Frame(Frame),
    SessionIdDecided,
}

/// A connection's state on the game thread: admitted or not, its session id, the packets waiting for the pre-login
/// pass, and its player once it has one.
pub struct Session {
    pub connection: Box<dyn Connection>,
    pub admitted: bool,
    /// The game time of its admission, while its session id waits on the lockstep timer; -1 otherwise.
    pub admitted_at: i64,
    /// Cleared by the first packet read: the session id is sent only to a client that has sent nothing yet
    /// (RSCSessionIdSender.java:26-37).
    pub can_send_session_id: bool,
    /// Set by a session request of the long form, whose id goes out as eight bytes (LoginPacketHandler.java:63-72).
    pub long_session_id: bool,
    pub waiting: VecDeque<Waiting>,
    pub player: Option<PlayerId>,
    pub closed: bool,
    pub refused: bool,
    pub session_id: i32,
    /// The id drawn at admission for the connection's own timer to send; the session's once the timer has run.
    pub drawn_session_id: i32,
    /// The packet the login handler was given.
    pub login_frame: Option<Frame>,
}

impl Session {
    pub fn new(connection: Box<dyn Connection>) -> Session {
        Session {
            connection,
            admitted: false,
            admitted_at: -1,
            can_send_session_id: true,
            long_session_id: false,
            waiting: VecDeque::new(),
            player: None,
            closed: false,
            refused: false,
            session_id: -1,
            drawn_session_id: -1,
            login_frame: None,
        }
    }
}
