//! `Wire`: the custom client's packets, what the generator sends, and the bit reader its view parses the server's mob
//! updates with. The framing is the server's own reader's (prelogin `ChannelFrames.encode`, a `U16` head).
//!
//! A frame the client sends is a u16 length counting the opcode and the payload, the opcode, the payload. One the
//! server sends is a u16 length counting itself and the opcode (payload + 3, RSCProtocolEncoderMain.java:33-39), the
//! opcode, the payload.

use fastrsc_prelogin::channel_frames;
use fastrsc_prelogin::frame_reader::Head;
use num_bigint::{BigInt, BigUint, Sign};

pub fn frame(opcode: i32, payload: &[u8]) -> Vec<u8> {
    channel_frames::encode(opcode, payload, Head::U16)
}

/// `new BigInteger(1, plain).modPow(exponent, modulus).toByteArray()`.
fn rsa(plain: &[u8], exponent: &BigUint, modulus: &BigUint) -> Vec<u8> {
    let c = BigUint::from_bytes_be(plain).modpow(exponent, modulus);
    BigInt::from_biguint(Sign::Plus, c).to_signed_bytes_be()
}

/// `String.format("%-20s", s)` in ISO-8859-1.
fn padded(s: &str) -> Vec<u8> {
    let mut b = latin1(s);
    while b.len() < 20 {
        b.push(b' ');
    }
    b
}

/// A string's ISO-8859-1 bytes: `?` for a character past it, as `String.getBytes` writes one.
pub fn latin1(s: &str) -> Vec<u8> {
    s.encode_utf16().map(|c| if c < 256 { c as u8 } else { b'?' }).collect()
}

/// The custom client's login payload (LoginPacketHandler.java:476-535): the password in an RSA block, then the
/// details block and the uid; the limitations follow where given.
fn login_payload(name: &str, password: &str, client_version: i32, exponent: &BigUint, modulus: &BigUint) -> Vec<u8> {
    let mut d = Vec::with_capacity(160);
    d.push(0);
    d.extend_from_slice(&client_version.to_be_bytes());
    d.extend_from_slice(&latin1(&format!("{name}\n")));
    d.push(1);
    let block = rsa(&padded(password), exponent, modulus);
    d.extend_from_slice(&(block.len() as u16).to_be_bytes());
    d.extend_from_slice(&block);
    // The login details block, which upstream decrypts and logs (LoginPacketHandler.java:494-501): an empty one
    // throws there and closes the connection.
    let details = rsa(&latin1("load client"), exponent, modulus);
    d.extend_from_slice(&(details.len() as u16).to_be_bytes());
    d.extend_from_slice(&details);
    d.extend_from_slice(&0i64.to_be_bytes());
    d
}

/// The custom client's login, then its limitations.
pub fn login(
    name: &str,
    password: &str,
    client_version: i32,
    exponent: &BigUint,
    modulus: &BigUint,
    limits: &[u8],
) -> Vec<u8> {
    let mut d = login_payload(name, password, client_version, exponent, modulus);
    d.extend_from_slice(limits);
    frame(0, &d)
}

/// The custom client's login with no limitations (`PersistLoad.loginFrame`).
pub fn login_without_limits(
    name: &str,
    password: &str,
    client_version: i32,
    exponent: &BigUint,
    modulus: &BigUint,
) -> Vec<u8> {
    frame(0, &login_payload(name, password, client_version, exponent, modulus))
}

/// The custom client's limitations, sent after the login (mudclient.java:15028-15052, ClientLimitations): the highest
/// id it can show of each kind, so an item past it is not refused. A client built on the world's own definitions
/// shows every one.
pub fn limitations(d: &fastrsc_world::defs::Definitions, skills: usize) -> Vec<u8> {
    fastrsc_server::login::login_request::world_limits(d, skills as i32)
}

/// A payload under construction.
#[derive(Default)]
pub struct Out {
    b: Vec<u8>,
}

impl Out {
    pub fn b(mut self, v: i32) -> Out {
        self.b.push(v as u8);
        self
    }

    pub fn s(mut self, v: i32) -> Out {
        self.b.push((v >> 8) as u8);
        self.b.push(v as u8);
        self
    }

    pub fn i(mut self, v: i32) -> Out {
        self.b.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn bytes(mut self, v: &[u8]) -> Out {
        self.b.extend_from_slice(v);
        self
    }

    pub fn done(self) -> Vec<u8> {
        self.b
    }
}

pub fn out() -> Out {
    Out::default()
}

// ---- what the client sends (opcodes as PayloadCustomParser reads them) ----

pub const HEARTBEAT: i32 = 67;
pub const WALK: i32 = 187;
pub const CHAT: i32 = 216;
pub const COMBAT_STYLE: i32 = 29;
pub const MENU_REPLY: i32 = 116;
pub const TALK: i32 = 153;
pub const NPC_COMMAND1: i32 = 202;
pub const NPC_COMMAND2: i32 = 203;
pub const OBJECT_COMMAND1: i32 = 136;
pub const OBJECT_COMMAND2: i32 = 79;
pub const ATTACK_NPC: i32 = 190;
pub const TAKE: i32 = 247;
pub const ITEM_COMMAND: i32 = 90;
pub const DROP: i32 = 246;
pub const BANK_CLOSE: i32 = 212;
pub const BANK_DEPOSIT: i32 = 23;
pub const BANK_DEPOSIT_ALL: i32 = 24;
pub const SHOP_CLOSE: i32 = 166;
pub const TRADE_REQUEST: i32 = 142;
pub const TRADE_ACCEPT: i32 = 55;
pub const TRADE_OFFER: i32 = 46;
pub const TRADE_DECLINE: i32 = 230;
pub const TRADE_CONFIRM: i32 = 104;
pub const LOGOUT: i32 = 102;
pub const USE_ITEM_ON_OBJECT: i32 = 115;
pub const BANK_WITHDRAW: i32 = 22;
pub const SHOP_BUY: i32 = 236;
pub const SHOP_SELL: i32 = 221;
pub const SLEEPWORD: i32 = 45;
pub const COMMAND: i32 = 38;
pub const PRIVATE_MESSAGE: i32 = 218;
pub const REMOVE_IGNORE: i32 = 241;
pub const ADD_DELAYED_IGNORE: i32 = 194;

/// A walk (WalkRequest): the first waypoint, then each later one as a signed byte offset from it. `path` holds packed
/// tiles (`y << 10 | x`), `from` to `to` exclusive.
pub fn walk(path: &[i32], from: usize, to: usize) -> Vec<u8> {
    let fx = path[from] & 0x3FF;
    let fy = ((path[from] as u32) >> 10) as i32;
    let mut o = out().s(fx).s(fy);
    for &p in &path[from + 1..to] {
        o = o.b((p & 0x3FF) - fx).b(((p as u32) >> 10) as i32 - fy);
    }
    o.done()
}

pub fn walk_to(x: i32, y: i32) -> Vec<u8> {
    out().s(x).s(y).done()
}

pub fn short_payload(v: i32) -> Vec<u8> {
    out().s(v).done()
}

pub fn tile(x: i32, y: i32) -> Vec<u8> {
    out().s(x).s(y).done()
}

pub fn take(x: i32, y: i32, id: i32) -> Vec<u8> {
    out().s(x).s(y).s(id).done()
}

/// An inventory command (ItemActionHandler): the slot, an amount, the command's index.
pub fn item_command(slot: i32, command_index: i32) -> Vec<u8> {
    out().s(slot).i(1).b(command_index).done()
}

/// A drop (ItemDropHandler): the slot, and the amount on a drop-X world.
pub fn drop(slot: i32, amount: i32, drop_x: bool) -> Vec<u8> {
    let o = out().s(slot);
    if drop_x { o.i(amount).done() } else { o.done() }
}

pub fn deposit(id: i32, amount: i32, notes: bool) -> Vec<u8> {
    let o = out().s(id).i(amount);
    if notes { o.b(0).done() } else { o.done() }
}

/// A withdrawal from the bank (PayloadCustomParser's WITHDRAW): the id, the amount, and the noted flag where the
/// world has bank notes.
pub fn withdraw(id: i32, amount: i32, notes: bool) -> Vec<u8> {
    let o = out().s(id).i(amount);
    if notes { o.b(0).done() } else { o.done() }
}

/// An inventory item used on the scenery at a tile: the tile, then the slot.
pub fn use_on_object(x: i32, y: i32, slot: i32) -> Vec<u8> {
    out().s(x).s(y).s(slot).done()
}

/// A shop's buy or sell: the item, the stock the client shows, the amount.
pub fn shop_trade(id: i32, stock: i32, amount: i32) -> Vec<u8> {
    out().s(id).s(stock).s(amount).done()
}

/// A string as the custom client writes one: its bytes, then a newline.
pub fn line(s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.push(10);
    b
}

/// A trade offer (PayloadCustomParser.java:793-808): the count, then each item's id, amount and noted flag.
pub fn offer(ids: &[i32], amounts: &[i32], count: usize) -> Vec<u8> {
    let mut o = out().b(count as i32);
    for i in 0..count {
        o = o.s(ids[i]).i(amounts[i]).s(0);
    }
    o.done()
}

/// Reads bits from a frame's payload as `PacketBuilder.writeBits` wrote them, most significant first.
#[derive(Default)]
pub struct Bits {
    pos: usize,
    end: usize,
}

impl Bits {
    pub fn on(&mut self, from: usize, length: usize) -> &mut Bits {
        self.pos = from * 8;
        self.end = (from + length) * 8;
        self
    }

    pub fn left(&self) -> i32 {
        self.end as i32 - self.pos as i32
    }

    pub fn read(&mut self, b: &[u8], n: u32) -> i32 {
        let mut v = 0i32;
        for _ in 0..n {
            let byte_at = self.pos >> 3;
            let bit = 7 - (self.pos & 7);
            v = v << 1 | (b[byte_at] as i32 >> bit & 1);
            self.pos += 1;
        }
        v
    }
}
