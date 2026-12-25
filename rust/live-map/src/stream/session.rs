//! What the stream reads and writes of a socket: Spring's `WebSocketSession`, its messages and `CloseStatus`.

use std::io;
use std::sync::Arc;

/// A message: `TextMessage` or `BinaryMessage`. One may be offered to many viewers; each sends it whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Text(Arc<str>),
    Binary(Arc<[u8]>),
}

impl Message {
    pub fn text(s: impl Into<Arc<str>>) -> Message {
        Message::Text(s.into())
    }

    /// `getPayloadLength`: a text's length in UTF-16 units, a binary's in bytes.
    pub fn payload_length(&self) -> usize {
        match self {
            Message::Text(s) => fastrsc_java::string::length(s),
            Message::Binary(b) => b.len(),
        }
    }
}

pub use fastrsc_http::websocket::CloseStatus;

/// `WebSocketSession`, as far as the stream uses it.
pub trait Session: Send + Sync {
    /// `getId`.
    fn id(&self) -> String;

    /// `isOpen`.
    fn is_open(&self) -> bool;

    /// `sendMessage`: blocks until the message is out; an error is the connection gone.
    fn send(&self, message: &Message) -> io::Result<()>;

    /// `close(status)`.
    fn close(&self, status: &CloseStatus) -> io::Result<()>;

    /// The time a close frame of a status other than 1000 may take to go out, ms (Tomcat's
    /// `ABNORMAL_SESSION_CLOSE_SEND_TIMEOUT` user property); a session without such a limit ignores it.
    fn give_close_frames_time(&self, _ms: u64) {}
}

/// A Tomcat session of the HTTP layer's ([`fastrsc_http::websocket::WsSession`]) as the stream uses it.
pub struct TomcatSession(pub Arc<fastrsc_http::websocket::WsSession>);

impl Session for TomcatSession {
    fn id(&self) -> String {
        self.0.id().to_string()
    }

    fn is_open(&self) -> bool {
        self.0.is_open()
    }

    fn send(&self, message: &Message) -> io::Result<()> {
        match message {
            Message::Text(t) => self.0.send_text(t),
            Message::Binary(b) => self.0.send_binary(b),
        }
    }

    fn close(&self, status: &CloseStatus) -> io::Result<()> {
        self.0.close(status)
    }

    fn give_close_frames_time(&self, ms: u64) {
        self.0.set_abnormal_close_send_timeout(ms);
    }
}
