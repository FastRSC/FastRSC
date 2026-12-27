//! One stress bot's connection, as a player's launcher makes it (docs/launcher-tunnel.md §6): a bot link of its own to
//! its realm's endpoint (a WebSocket with the `fastrsc-bot.1` subprotocol, or the TCP bot transport), signed in with
//! the account's own session token in HELLO, then one channel OPENed on its world with the custom client's version and
//! limits. Inside the channel the custom family's frames go both ways, the world's read into the bot's [`View`] and
//! its activity run on each player update, as [`crate::client::Client`] runs one on a socket.

use super::{Bot, Global, World};
use crate::act::Act;
use crate::client::{Ctx, nano_time, parsed};
use crate::view::View;
use crate::wire as game;
use fastrsc_botlink::wire::{self, In, Out};
use fastrsc_java::SplittableRandom;
use futures_util::{SinkExt, StreamExt};
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{self, Message};

/// How long a link may stay silent before it is taken for lost (the launcher's `SILENCE`).
const SILENCE: Duration = Duration::from_secs(45);
/// How long a logout may take before the link is closed anyway.
const LOGOUT_WAIT: i64 = 15_000_000_000;
const CHANNEL: i32 = 1;

thread_local! {
    /// A frame's payload as the view reads it: the view may read a little past a short frame, as the Java client's
    /// read buffer lets it.
    static SCRATCH: RefCell<Vec<u8>> = RefCell::new(vec![0u8; 4096]);
}

enum Conn {
    Ws(Box<WebSocketStream<TcpStream>>),
    Tcp(TcpStream, Vec<u8>),
}

impl Conn {
    async fn send(&mut self, b: Vec<u8>) -> Result<(), String> {
        match self {
            Conn::Ws(ws) => ws.send(Message::Binary(b.into())).await.map_err(|e| e.to_string()),
            Conn::Tcp(s, _) => s.write_all(&b).await.map_err(|e| e.to_string()),
        }
    }

    /// The next bytes the server sent; None once the connection has ended.
    async fn recv(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self {
            Conn::Ws(ws) => loop {
                match ws.next().await {
                    None => return Ok(None),
                    Some(Err(e)) => return Err(e.to_string()),
                    Some(Ok(Message::Binary(b))) => return Ok(Some(b.to_vec())),
                    Some(Ok(Message::Close(_))) => return Ok(None),
                    Some(Ok(_)) => {}
                }
            },
            Conn::Tcp(s, buf) => {
                let n = s.read(buf).await.map_err(|e| e.to_string())?;
                Ok(if n == 0 { None } else { Some(buf[..n].to_vec()) })
            }
        }
    }

    async fn close(self) {
        match self {
            Conn::Ws(mut ws) => {
                let _ = tokio::time::timeout(Duration::from_secs(2), ws.send(Message::Close(None))).await;
            }
            Conn::Tcp(mut s, _) => {
                let _ = s.shutdown().await;
            }
        }
    }
}

/// How a session ended.
pub enum End {
    /// Logged out because the bot is no longer wanted, or the client is stopping.
    Done,
    /// The OPEN refused: OPENED's status, the family's code, and the retry hint.
    Refused(u8, u8, u64),
    /// The link ended by the server: ERROR's code, or CLOSED's reason (as 100 + reason).
    Ended(u64),
    /// Lost: silent, closed, or failed (connect, handshake, a malformed frame).
    Lost(String),
}

async fn connect(g: &Global, w: &World, bot: &Bot) -> Result<Conn, String> {
    let tcp = TcpStream::connect(&w.addr).await.map_err(|e| format!("connect {}: {e}", w.addr))?;
    tcp.set_nodelay(true).map_err(|e| e.to_string())?;
    if !w.ws {
        return Ok(Conn::Tcp(tcp, vec![0u8; 16 * 1024]));
    }
    use tungstenite::client::IntoClientRequest;
    let mut req = w.url.as_str().into_client_request().map_err(|e| e.to_string())?;
    req.headers_mut().insert("Sec-WebSocket-Protocol", wire::SUBPROTOCOL.parse().expect("a header value"));
    if let Some(base) = g.client_base {
        let client = std::net::Ipv4Addr::from(base.wrapping_add(bot.number as u32));
        req.headers_mut().insert("CF-Connecting-IP", client.to_string().parse().expect("a header value"));
    }
    let config = tungstenite::protocol::WebSocketConfig::default()
        .read_buffer_size(g.read_buffer)
        .write_buffer_size(0)
        .max_message_size(Some(16 << 20));
    let (ws, resp) = tokio::time::timeout(
        Duration::from_secs(20),
        tokio_tungstenite::client_async_with_config(req, tcp, Some(config)),
    )
    .await
    .map_err(|_| "the WebSocket handshake timed out".to_string())?
    .map_err(|e| e.to_string())?;
    let said = resp.headers().get("sec-websocket-protocol").and_then(|v| v.to_str().ok()).unwrap_or("");
    if said != wire::SUBPROTOCOL {
        return Err(format!("{} took no {} (said {said:?})", w.url, wire::SUBPROTOCOL));
    }
    Ok(Conn::Ws(Box::new(ws)))
}

/// A link's bytes after WELCOME, decompressed when the server compresses them.
struct Inflow {
    zstd: Option<zstd::stream::raw::Decoder<'static>>,
    buf: Vec<u8>,
    at: usize,
    /// Where the link's bytes after WELCOME go as the server compressed them, decoded: `--dump`.
    dump: Option<std::fs::File>,
}

impl Inflow {
    fn feed(&mut self, b: &[u8]) -> Result<(), String> {
        if self.at > 0 && self.at == self.buf.len() {
            self.buf.clear();
            self.at = 0;
        } else if self.at > 64 * 1024 {
            self.buf.drain(..self.at);
            self.at = 0;
        }
        match &mut self.zstd {
            None => self.buf.extend_from_slice(b),
            Some(z) => {
                use zstd::stream::raw::{InBuffer, Operation, OutBuffer};
                let mut input = InBuffer::around(b);
                let mut chunk = [0u8; 16 * 1024];
                loop {
                    let mut o = OutBuffer::around(&mut chunk[..]);
                    z.run(&mut input, &mut o).map_err(|e| format!("zstd: {e}"))?;
                    let n = o.pos();
                    self.buf.extend_from_slice(&chunk[..n]);
                    if let Some(d) = &mut self.dump {
                        use std::io::Write;
                        d.write_all(&chunk[..n]).map_err(|e| format!("--dump: {e}"))?;
                    }
                    if input.pos() >= b.len() && n < chunk.len() {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// The next whole frame's head and its payload's range in `buf`, if one is in.
    fn next(&mut self) -> Result<Option<(u64, usize, usize)>, String> {
        let rest = &self.buf[self.at..];
        let mut r = In::new(rest);
        let Ok(head) = r.uv() else { return Ok(None) };
        let Ok(len) = r.uv() else { return Ok(None) };
        if len as usize > wire::MAX_FRAME {
            return Err(format!("a frame of {len} bytes"));
        }
        let from = rest.len() - r.remaining();
        if r.remaining() < len as usize {
            return Ok(None);
        }
        let start = self.at + from;
        self.at = start + len as usize;
        Ok(Some((head, start, start + len as usize)))
    }
}

/// The bot's game state for one session.
struct Play {
    view: View,
    act: Option<Act>,
    /// The channel's game bytes not yet a whole frame.
    game: Vec<u8>,
    /// What the bot writes this round, the custom client's frames.
    out: Vec<u8>,
    next_chat: i64,
    next_beat: i64,
    next_style: i64,
    logging_out: Option<i64>,
}

/// One session of `bot`: connect, sign in, open, play until the bot is no longer wanted or the link ends.
pub async fn session(g: &Arc<Global>, bot: &Bot, r: &mut SplittableRandom) -> End {
    let w = &g.worlds[bot.world];
    let s = &w.stats;
    let mut conn = match connect(g, w, bot).await {
        Ok(c) => c,
        Err(e) => return End::Lost(e),
    };
    let mut hello = wire::preamble().to_vec();
    let mut h = Out::new().str("fastrsc-stress").str(&bot.token);
    h = if g.zstd_window > 0 { h.uv(wire::ZSTD).u8(g.zstd_window) } else { h.uv(0) };
    hello.extend_from_slice(&h.control(wire::HELLO));
    if let Err(e) = conn.send(hello).await {
        return End::Lost(e);
    }
    let mut inflow = Inflow { zstd: None, buf: Vec::with_capacity(4096), at: 0, dump: None };
    let mut welcomed = false;
    let mut open_sent = false;
    let mut opened = false;
    let mut play = Play {
        view: View::new(w.pop.rules.stackable.clone(), w.pop.rules.notes),
        act: None,
        game: Vec::new(),
        out: Vec::new(),
        next_chat: 0,
        next_beat: 0,
        next_style: 0,
        logging_out: None,
    };
    let end = loop {
        let got = match tokio::time::timeout(SILENCE, conn.recv()).await {
            Err(_) => break End::Lost("silent".into()),
            Ok(Err(e)) => break End::Lost(e),
            Ok(Ok(None)) => break End::Lost("closed".into()),
            Ok(Ok(Some(b))) => b,
        };
        s.bytes_in.fetch_add(got.len() as u64, Relaxed);
        s.messages_in.fetch_add(1, Relaxed);
        if let Err(e) = inflow.feed(&got) {
            break End::Lost(e);
        }
        let mut control = Out::new();
        let mut ended = None;
        loop {
            let f = match inflow.next() {
                Err(e) => {
                    ended = Some(End::Lost(e));
                    break;
                }
                Ok(None) => break,
                Ok(Some(f)) => f,
            };
            let (head, from, to) = f;
            if head & 1 == 0 {
                if (head >> 1) as i32 == CHANNEL && opened {
                    play.game.extend_from_slice(&inflow.buf[from..to]);
                    if let Err(e) = frames(g, w, bot, r, &mut play) {
                        ended = Some(End::Lost(e));
                        break;
                    }
                }
                continue;
            }
            let mut p = In::new(&inflow.buf[from..to]);
            match head >> 1 {
                wire::WELCOME => {
                    let _protocol = p.uv();
                    let caps = p.uv().unwrap_or(0);
                    welcomed = true;
                    if caps & wire::ZSTD != 0 {
                        let mut z = match zstd::stream::raw::Decoder::new() {
                            Ok(z) => z,
                            Err(e) => {
                                ended = Some(End::Lost(format!("zstd: {e}")));
                                break;
                            }
                        };
                        let _ = z.set_parameter(zstd::stream::raw::DParameter::WindowLogMax(u32::from(g.zstd_window)));
                        let rest = inflow.buf[inflow.at..].to_vec();
                        inflow.buf.clear();
                        inflow.at = 0;
                        inflow.zstd = Some(z);
                        if let Some(dir) = g.dump.as_ref().filter(|_| (bot.number as u32) < g.dump_bots) {
                            let path = dir.join(format!("{}-{}.link", bot.number, bot.name));
                            match std::fs::File::create(&path) {
                                Ok(f) => inflow.dump = Some(f),
                                Err(e) => {
                                    ended = Some(End::Lost(format!("--dump {}: {e}", path.display())));
                                    break;
                                }
                            }
                        }
                        if let Err(e) = inflow.feed(&rest) {
                            ended = Some(End::Lost(e));
                            break;
                        }
                    }
                    let open = Out::new()
                        .uv(CHANNEL as u64)
                        .uv(bot.world_number as u64)
                        .uv(g.version as u64)
                        .str(&bot.name)
                        .i64(bot.uid)
                        .bytes(&w.limits);
                    control.extend(&open.control(wire::OPEN));
                    s.opening.fetch_add(1, Relaxed);
                    open_sent = true;
                }
                wire::OPENED => {
                    let _channel = p.uv();
                    let status = p.u8().unwrap_or(255);
                    let code = p.u8().unwrap_or(0);
                    let retry = p.uv().unwrap_or(0);
                    s.opening.fetch_sub(1, Relaxed);
                    open_sent = false;
                    if status != wire::OK {
                        ended = Some(End::Refused(status, code, retry));
                        break;
                    }
                    opened = true;
                    s.online.fetch_add(1, Relaxed);
                    s.logins.fetch_add(1, Relaxed);
                    let now = nano_time();
                    play.next_chat = now + ms(i64::from(r.next_int_range(5_000, 60_000)));
                    play.next_beat = now + ms(5000);
                    play.next_style = now + ms(i64::from(r.next_int_range(30_000, 300_000)));
                }
                wire::PING => {
                    let nonce = p.uv().unwrap_or(0);
                    control.extend(&Out::with_capacity(10).uv(nonce).control(wire::PONG));
                }
                wire::CLOSED => {
                    let _ = p.uv();
                    let reason = p.u8().unwrap_or(0);
                    ended = Some(End::Ended(100 + u64::from(reason)));
                    break;
                }
                wire::ERROR => {
                    ended = Some(End::Ended(p.uv().unwrap_or(0)));
                    break;
                }
                _ => {}
            }
        }
        if !welcomed && ended.is_none() && inflow.buf.len() > wire::MAX_FRAME {
            ended = Some(End::Lost("no WELCOME".into()));
        }
        if opened && play.logging_out.is_none() && !g.wanted(bot) {
            play.out.extend_from_slice(&game::frame(game::LOGOUT, &[]));
            play.logging_out = Some(nano_time());
        }
        if let Some(t) = play.logging_out
            && nano_time() - t > LOGOUT_WAIT
        {
            ended = Some(End::Done);
        }
        let mut send = control.take();
        if !play.out.is_empty() {
            let mut d = Out::with_capacity(play.out.len() + 8);
            d.data(CHANNEL, &play.out);
            send.extend_from_slice(d.array());
            play.out.clear();
        }
        if !send.is_empty() {
            s.bytes_out.fetch_add(send.len() as u64, Relaxed);
            s.messages_out.fetch_add(1, Relaxed);
            if let Err(e) = conn.send(send).await {
                ended.get_or_insert(End::Lost(e));
            }
        }
        if let Some(e) = ended {
            break e;
        }
        if play.view.dead {
            s.deaths.fetch_add(1, Relaxed);
        }
    };
    if opened {
        s.online.fetch_sub(1, Relaxed);
    }
    if open_sent {
        s.opening.fetch_sub(1, Relaxed);
    }
    let end = match end {
        End::Lost(_) | End::Ended(_) if play.logging_out.is_some() => End::Done,
        e => e,
    };
    conn.close().await;
    end
}

fn ms(ms: i64) -> i64 {
    ms * 1_000_000
}

/// The channel's whole frames, each read into the view; on each player update the bot's tick.
fn frames(g: &Global, w: &World, bot: &Bot, r: &mut SplittableRandom, play: &mut Play) -> Result<(), String> {
    let mut at = 0;
    while play.game.len() - at >= 3 {
        let length = u16::from_be_bytes([play.game[at], play.game[at + 1]]) as usize;
        if length < 3 {
            return Err(format!("a game frame of length {length}"));
        }
        if play.game.len() - at < length {
            break;
        }
        let opcode = i32::from(play.game[at + 2]);
        let payload = length - 3;
        let from = at + 3;
        at += length;
        if !parsed(opcode) {
            continue;
        }
        SCRATCH.with(|sc| {
            let mut sc = sc.borrow_mut();
            if sc.len() < payload.max(1024) {
                sc.resize(payload.max(1024), 0);
            }
            sc[..payload].copy_from_slice(&play.game[from..from + payload]);
            play.view.frame(opcode, &sc, 0, payload);
        });
        match opcode {
            131 => {
                let message = play.view.message.clone();
                let mut out = std::mem::take(&mut play.out);
                if let Some(act) = play.act.as_mut() {
                    let idle = act.is_idle();
                    let mut ctx = Ctx::new(
                        &w.pop,
                        &mut play.view,
                        r,
                        &bot.plan,
                        bot.number,
                        &g.levels,
                        &mut out,
                        &bot.name,
                        idle,
                    );
                    act.heard(&mut ctx, &message);
                }
                play.out = out;
            }
            191 if play.logging_out.is_none() => tick(g, w, bot, r, play)?,
            4 => return Err("logged out by the world".into()),
            _ => {}
        }
    }
    play.game.drain(..at);
    Ok(())
}

fn tick(g: &Global, w: &World, bot: &Bot, r: &mut SplittableRandom, play: &mut Play) -> Result<(), String> {
    let s = &w.stats;
    s.ticks.fetch_add(1, Relaxed);
    if !play.view.placed {
        return Ok(());
    }
    let started = nano_time();
    let mut out = std::mem::take(&mut play.out);
    let mut ctx = Ctx::new(&w.pop, &mut play.view, r, &bot.plan, bot.number, &g.levels, &mut out, &bot.name, false);
    let act = match play.act.as_mut() {
        Some(a) => a,
        None => play.act.insert(Act::stress(&mut ctx, &bot.job)),
    };
    ctx.act_is_idle = act.is_idle();
    let done = act.tick(&mut ctx);
    if let Some(next) = ctx.replacement.take() {
        *act = next;
    }
    done.map_err(|e| e.to_string())?;
    let now = nano_time();
    let chat_rate = g.chat_rate.load(Relaxed);
    if chat_rate > 0 && now >= play.next_chat {
        let line = crate::act::LINES[ctx.r.next_int_bound(crate::act::LINES.len() as i32) as usize];
        let chat = fastrsc_server::protocol::chat_cipher::encode(line).expect("a chat line the cipher encodes");
        ctx.send(game::CHAT, &chat).map_err(|e| e.to_string())?;
        ctx.pop.did("chat");
        let gap = i64::from(ctx.r.next_int_range(30_000, 120_000)) * 100 / i64::from(chat_rate);
        play.next_chat = now + ms(gap);
    }
    if now >= play.next_style {
        let style = ctx.r.next_int_bound(4) as u8;
        ctx.send(game::COMBAT_STYLE, &[style]).map_err(|e| e.to_string())?;
        play.next_style = now + ms(i64::from(ctx.r.next_int_range(120_000, 600_000)));
    }
    if now >= play.next_beat {
        ctx.send(game::HEARTBEAT, &[]).map_err(|e| e.to_string())?;
        play.next_beat = now + ms(5000);
    }
    play.out = out;
    s.acts.fetch_add(1, Relaxed);
    s.act_nanos.fetch_add((nano_time() - started) as u64, Relaxed);
    Ok(())
}
