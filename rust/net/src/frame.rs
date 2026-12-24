//! A connection's [`FrameReader`], its frames handed on as the world's [`Frame`]s, each marked with whether the
//! connection had a player when it was read.

use crate::Locked;
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{self, Client, FrameReader, Framing, Head};
use fastrsc_prelogin::isaac::Isaac;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

/// The most bytes any framing's frame takes.
pub const MAX_FRAME: usize = frame_reader::MAX_FRAME;

/// One decoded inbound packet: its opcode, its payload, and the wire bytes it took, framing included.
///
/// `joined`: whether the connection had a player in the world when the packet was read: upstream's handler and decoder
/// decide a packet's path then (RSCConnectionHandler.java:65-122).
///
/// `length`: upstream's `Packet.getLength`, the payload buffer's capacity (Packet.java:63-65): the payload's length,
/// but for an authentic frame with a one-byte length the opcode's byte too, as the decoder sizes that buffer before it
/// reads the opcode out of it (RSCProtocolDecoder.java:56-66, :166-172).
///
/// `head`: how it was framed on the wire; none for a frame not read off one.
///
/// `map`: whether a map control sent it (docs/2026-11-24-world-map.md §7.8): a custom client's packet whatever the
/// session's family, read with the custom parser. A deliberate deviation (design §2, D-map-control).
///
/// `hosted`: a hosted bot's engine sent it (docs/hosted-engine.md): its opcode a typed command's kind, its payload the
/// command's fields. `relabel`: a recorded custom client's packet played on a hosted seat (the relabel replay), read
/// with the custom parser when it is handled. A deliberate deviation (design §2, D-hosted-engine).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub opcode: i32,
    pub payload: Vec<u8>,
    pub wire_bytes: usize,
    pub joined: bool,
    pub length: i32,
    pub head: Option<Head>,
    pub map: bool,
    pub hosted: bool,
    pub relabel: bool,
}

impl Frame {
    /// A frame not read off a wire, its length its payload's.
    pub fn new(opcode: i32, payload: Vec<u8>, wire_bytes: usize, joined: bool) -> Frame {
        let length = payload.len() as i32;
        Frame { opcode, payload, wire_bytes, joined, length, head: None, map: false, hosted: false, relabel: false }
    }
}

enum Install {
    Authentic(Box<Isaac>, Option<OpcodeCheck>),
    Plain(Framing),
}

/// One connection's decoder. One IO thread feeds it; the game thread installs a framing at the join, from inside the
/// feed's own hand-over too, which the reader takes up before its next frame.
pub struct FrameDecoder {
    reader: Mutex<FrameReader>,
    install: Mutex<Option<Install>>,
    client: AtomicU8,
}

impl Default for FrameDecoder {
    fn default() -> FrameDecoder {
        FrameDecoder::new()
    }
}

fn code(c: Client) -> u8 {
    match c {
        Client::Unknown => 0,
        Client::Custom => 1,
        Client::Authentic => 2,
    }
}

impl FrameDecoder {
    pub fn new() -> FrameDecoder {
        FrameDecoder { reader: Mutex::new(FrameReader::new()), install: Mutex::new(None), client: AtomicU8::new(0) }
    }

    fn take_up(&self, reader: &mut FrameReader) {
        match self.install.locked().take() {
            Some(Install::Authentic(isaac, check)) => reader.authentic(*isaac, check),
            Some(Install::Plain(framing)) => reader.plain(framing),
            None => {}
        }
    }

    /// Takes `input` and hands every packet it completes to `out`.
    pub fn feed(&self, input: &[u8], joined: bool, out: &mut dyn FnMut(Frame)) {
        let mut reader = self.reader.locked();
        self.take_up(&mut reader);
        reader.feed(input, &mut |reader, f| {
            out(Frame {
                opcode: f.opcode,
                payload: f.payload,
                wire_bytes: f.wire_bytes,
                joined,
                length: f.length,
                head: Some(f.head),
                map: false,
                hosted: false,
                relabel: false,
            });
            self.take_up(reader);
        });
        self.client.fetch_max(code(reader.client()), Ordering::SeqCst);
    }

    /// Whether the stream is stuck for good: past any frame's size, its head a zero length under every framing it may
    /// take.
    pub fn stalled(&self) -> bool {
        self.reader.locked().stalled()
    }

    /// Whether the stream broke as upstream's decoder throws on it, which closes the connection.
    pub fn broken(&self) -> bool {
        self.reader.locked().broken()
    }

    /// `loadingComplete` for an ISAAC family (LoginPacketHandler.java:209-217, :291-299): the inbound cipher, then the
    /// connection's client version, which picks the check. Game thread; the reader takes it up before its next frame.
    pub fn authentic(&self, isaac: Isaac, check: Option<OpcodeCheck>) {
        *self.install.locked() = Some(Install::Authentic(Box::new(isaac), check));
        self.client.store(code(Client::Authentic), Ordering::SeqCst);
    }

    /// `loadingComplete` for a family without ISAAC (LoginPacketHandler.java:377-395, :445-462): the connection's
    /// client version, which selects clear opcodes from 93 to 182 or the u16 frames from 14 to 92
    /// (RSCProtocolDecoder.java:239-324).
    pub fn plain(&self, framing: Framing) {
        *self.install.locked() = Some(Install::Plain(framing));
        self.client.store(code(Client::Authentic), Ordering::SeqCst);
    }

    /// A bot channel's stream (docs/bot-transport.md §3.4): the custom client's from its first byte, as its login frame
    /// is the transport's and never sniffed. Before any byte is fed.
    pub fn mark_custom(&self) {
        self.reader.locked().mark_custom();
        self.client.fetch_max(code(Client::Custom), Ordering::SeqCst);
    }

    /// A bot channel reattached on another link (docs/bot-transport.md §3.10): the bytes of a frame the lost link left
    /// part-way are dropped, and the next byte starts a frame; the framing stays.
    pub fn discard_partial(&self) {
        self.reader.locked().discard_partial();
    }

    /// The connection's `authenticClient` as it stands, for the login handler (LoginPacketHandler.java:84-92).
    pub fn client(&self) -> Client {
        match self.client.load(Ordering::SeqCst) {
            0 => Client::Unknown,
            1 => Client::Custom,
            _ => Client::Authentic,
        }
    }
}
