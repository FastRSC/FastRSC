//! One link's byte stream (bot-link's `Pipe`): a socket, plain or TLS, or a WebSocket's binary messages, whose
//! boundaries carry nothing.

use super::wire;
use crate::http::Url;
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{self, Message, protocol::CloseFrame, protocol::frame::coding::CloseCode};

pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

/// Why this side ends a pipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Done,
    Protocol,
    Failed,
}

/// How long a Close this side sent waits for the server's.
pub const CLOSE_WAIT: Duration = Duration::from_millis(2000);

type Ws = tokio_tungstenite::WebSocketStream<Box<dyn Io>>;

pub enum Writer {
    Raw(tokio::io::WriteHalf<Box<dyn Io>>),
    Ws(futures_util::stream::SplitSink<Ws, Message>),
}

pub enum Reader {
    Raw(tokio::io::ReadHalf<Box<dyn Io>>),
    Ws(futures_util::stream::SplitStream<Ws>),
}

/// A connect that failed: `refused` when nothing listened on the port.
#[derive(Debug, Clone)]
pub struct ConnectError {
    pub message: String,
    pub refused: bool,
}

fn io_err(e: std::io::Error) -> ConnectError {
    ConnectError { refused: e.kind() == std::io::ErrorKind::ConnectionRefused, message: e.to_string() }
}

pub fn plaintext(u: &Url) -> bool {
    u.scheme == "tcp" || u.scheme == "ws"
}

/// Whether `u`'s host is a loopback address; false for one that does not resolve.
pub async fn loopback(u: &Url) -> bool {
    let h = u.host_name().to_string();
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return ip.is_loopback();
    }
    match tokio::net::lookup_host((h.as_str(), 0)).await {
        Ok(mut a) => a.next().map(|a| a.ip().is_loopback()).unwrap_or(false),
        Err(_) => false,
    }
}

async fn tcp(u: &Url, timeout: Duration) -> Result<TcpStream, ConnectError> {
    let addr = (u.host_name().to_string(), u.port);
    let s = match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => return Err(io_err(e)),
        Err(_) => return Err(ConnectError { message: "connect timed out".into(), refused: false }),
    };
    let _ = s.set_nodelay(true);
    Ok(s)
}

async fn tls(
    u: &Url,
    s: TcpStream,
    config: std::sync::Arc<rustls::ClientConfig>,
    timeout: Duration,
) -> Result<Box<dyn Io>, ConnectError> {
    let name = crate::tls::server_name(&u.host).map_err(|m| ConnectError { message: m, refused: false })?;
    let c = tokio_rustls::TlsConnector::from(config);
    match tokio::time::timeout(timeout, c.connect(name, s)).await {
        Ok(Ok(t)) => Ok(Box::new(t)),
        Ok(Err(e)) => Err(ConnectError { message: e.to_string(), refused: false }),
        Err(_) => Err(ConnectError { message: "TLS handshake timed out".into(), refused: false }),
    }
}

/// Opens a pipe to `uri`: `ws://` and `wss://` as a WebSocket with the bot subprotocol, `tcp://` and `tls://` raw.
pub async fn open(uri: &str, timeout: Duration) -> Result<(Writer, Reader), ConnectError> {
    let u = Url::parse(uri).map_err(|m| ConnectError { message: m, refused: false })?;
    match u.scheme.as_str() {
        "tcp" | "tls" => {
            if !uri.contains("://") || u.port == 0 {
                return Err(ConnectError {
                    message: format!("a tcp:// or tls:// link names a host and a port: {}", uri),
                    refused: false,
                });
            }
            let s = tcp(&u, timeout).await?;
            let io: Box<dyn Io> =
                if u.scheme == "tls" { tls(&u, s, crate::tls::raw(), timeout).await? } else { Box::new(s) };
            let (r, w) = tokio::io::split(io);
            Ok((Writer::Raw(w), Reader::Raw(r)))
        }
        "ws" | "wss" => {
            let s = tcp(&u, timeout).await.map_err(|e| ConnectError {
                message: format!("WebSocket to {} failed: {}", uri, e.message),
                refused: e.refused,
            })?;
            let io: Box<dyn Io> =
                if u.scheme == "wss" { tls(&u, s, crate::tls::http(), timeout).await? } else { Box::new(s) };
            use tungstenite::client::IntoClientRequest;
            let mut req =
                uri.into_client_request().map_err(|e| ConnectError { message: e.to_string(), refused: false })?;
            req.headers_mut().insert("Sec-WebSocket-Protocol", wire::SUBPROTOCOL.parse().expect("header"));
            let config = tungstenite::protocol::WebSocketConfig::default()
                .read_buffer_size(16 * 1024)
                .write_buffer_size(0)
                .max_message_size(Some(16 << 20));
            let handshake = tokio_tungstenite::client_async_with_config(req, io, Some(config));
            let (ws, resp) = match tokio::time::timeout(timeout + Duration::from_secs(1), handshake).await {
                Ok(Ok(x)) => x,
                Ok(Err(e)) => {
                    return Err(ConnectError {
                        message: format!("WebSocket to {} failed: {}", uri, e),
                        refused: false,
                    });
                }
                Err(_) => {
                    return Err(ConnectError { message: format!("WebSocket to {} timed out", uri), refused: false });
                }
            };
            let said =
                resp.headers().get("sec-websocket-protocol").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            if said != wire::SUBPROTOCOL {
                return Err(ConnectError {
                    message: format!(
                        "{} did not take the {} subprotocol (said \"{}\"): no bot transport there",
                        uri,
                        wire::SUBPROTOCOL,
                        said
                    ),
                    refused: false,
                });
            }
            let (w, r) = ws.split();
            Ok((Writer::Ws(w), Reader::Ws(r)))
        }
        _ => Err(ConnectError {
            message: format!("a bot link is ws://, wss://, tcp:// or tls://, not {}", uri),
            refused: false,
        }),
    }
}

impl Writer {
    pub async fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        match self {
            Writer::Raw(w) => {
                w.write_all(bytes).await.map_err(|e| e.to_string())?;
                w.flush().await.map_err(|e| e.to_string())
            }
            Writer::Ws(w) => {
                for chunk in bytes.chunks(wire::MAX_WS_MESSAGE) {
                    w.send(Message::Binary(chunk.to_vec().into()))
                        .await
                        .map_err(|e| format!("WebSocket send failed: {}", e))?;
                }
                Ok(())
            }
        }
    }

    /// Ends the pipe for `why`: a WebSocket's Close of 1000 or 1008 first where it ended in order.
    pub async fn close(self, why: Why) {
        match self {
            Writer::Raw(mut w) => {
                let _ = w.shutdown().await;
            }
            Writer::Ws(mut w) => {
                if why != Why::Failed {
                    let code = if why == Why::Done { CloseCode::Normal } else { CloseCode::Policy };
                    let _ = tokio::time::timeout(
                        CLOSE_WAIT,
                        w.send(Message::Close(Some(CloseFrame { code, reason: "".into() }))),
                    )
                    .await;
                }
            }
        }
    }
}

/// What a read gave: bytes, or the end with why.
pub enum Read {
    Bytes(Vec<u8>),
    End(Option<String>),
}

impl Reader {
    pub async fn read(&mut self, buf: &mut [u8]) -> Read {
        match self {
            Reader::Raw(r) => match r.read(buf).await {
                Ok(0) => Read::End(None),
                Ok(n) => Read::Bytes(buf[..n].to_vec()),
                Err(e) => Read::End(Some(e.to_string())),
            },
            Reader::Ws(r) => loop {
                match r.next().await {
                    None => return Read::End(Some("WebSocket closed: 1006 ".into())),
                    Some(Ok(Message::Binary(b))) => return Read::Bytes(b.to_vec()),
                    Some(Ok(Message::Close(f))) => {
                        let (code, reason) = match f {
                            Some(f) => (u16::from(f.code), f.reason.to_string()),
                            None => (1005, String::new()),
                        };
                        return Read::End(Some(format!("WebSocket closed: {} {}", code, reason)));
                    }
                    Some(Ok(Message::Text(_))) => {
                        return Read::End(Some("a text message from the server, which sends binary alone".into()));
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return Read::End(Some(ws_error(e))),
                }
            },
        }
    }

    pub fn web_socket(&self) -> bool {
        matches!(self, Reader::Ws(_))
    }
}

/// A WebSocket's failure as Java's client tells it: a connection that ended without a Close is the Close 1006 it reports.
fn ws_error(e: tungstenite::Error) -> String {
    use tungstenite::error::ProtocolError;
    match e {
        tungstenite::Error::ConnectionClosed
        | tungstenite::Error::AlreadyClosed
        | tungstenite::Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => "WebSocket closed: 1006 ".into(),
        tungstenite::Error::Io(io) if io.kind() == std::io::ErrorKind::ConnectionReset => "Connection reset".into(),
        tungstenite::Error::Io(io) => io.to_string(),
        other => other.to_string(),
    }
}
