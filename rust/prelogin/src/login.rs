//! Each family's login packet (prelogin `AuthenticLogin`, the `rev235`, `rev203`, `rev177` and `rev69` `LoginBlock`s,
//! `CustomLogin`, `CustomPreLogin`). `Err` is where upstream's read throws, which closes the connection unanswered.

use super::client_command::signed_char;
use super::usernames;
use fastrsc_java::string as jstr;

pub type Decrypt<'a> = &'a dyn Fn(&[u8]) -> Result<Vec<u8>, String>;

/// A `ByteBuffer` read, each read past the end an error.
pub struct Buf<'a> {
    b: &'a [u8],
    at: usize,
}

type R<T> = Result<T, String>;

fn under() -> String {
    "BufferUnderflowException".into()
}

impl<'a> Buf<'a> {
    pub fn new(b: &'a [u8]) -> Buf<'a> {
        Buf { b, at: 0 }
    }
    pub fn get(&mut self) -> R<u8> {
        if self.at >= self.b.len() {
            return Err(under());
        }
        self.at += 1;
        Ok(self.b[self.at - 1])
    }
    pub fn short(&mut self) -> R<i16> {
        if self.b.len() - self.at < 2 {
            return Err(under());
        }
        let v = i16::from_be_bytes([self.b[self.at], self.b[self.at + 1]]);
        self.at += 2;
        Ok(v)
    }
    pub fn int(&mut self) -> R<i32> {
        if self.b.len() - self.at < 4 {
            return Err(under());
        }
        let v = i32::from_be_bytes(self.b[self.at..self.at + 4].try_into().expect("4"));
        self.at += 4;
        Ok(v)
    }
    pub fn long(&mut self) -> R<i64> {
        if self.b.len() - self.at < 8 {
            return Err(under());
        }
        let v = i64::from_be_bytes(self.b[self.at..self.at + 8].try_into().expect("8"));
        self.at += 8;
        Ok(v)
    }
    pub fn bytes(&mut self, n: usize) -> R<&'a [u8]> {
        if self.b.len() - self.at < n {
            return Err(under());
        }
        self.at += n;
        Ok(&self.b[self.at - n..self.at])
    }
    pub fn remaining(&self) -> usize {
        self.b.len() - self.at
    }
}

pub const RETRO: i32 = -1;

/// The version an authentic client's login packet carries (`AuthenticLogin.version`), leaving `in` after it.
pub fn version(input: &mut Buf, length: i32) -> R<i32> {
    let info = input.get()? as i32;
    let info2 = input.get()? as i32;
    if length == 30 || length == 34 || length == 38 {
        return Ok(RETRO);
    }
    if !((info == 0 || info == 1) && info2 == 0) {
        return Ok(info << 8 | info2);
    }
    let info3 = input.get()? as i32;
    if info3 != 0 && info3 <= 204 {
        return Ok(info3);
    }
    Ok(info3 << 16 | input.short()? as i32)
}

fn int_at(b: &[u8], at: usize) -> R<i32> {
    if at + 4 > b.len() {
        return Err("ArrayIndexOutOfBoundsException".into());
    }
    Ok(i32::from_be_bytes(b[at..at + 4].try_into().expect("4")))
}

/// A login read: the version, the name, the password, an ISAAC family's keys, and the twelve nonces: five ints and
/// three bytes of the RSA block, six ints of the XTEA block (LoginPacketHandler.java:164-185).
#[derive(Debug, Clone, PartialEq)]
pub struct Rev235 {
    pub version: i32,
    pub keys: [i32; 4],
    pub password: String,
    pub nonces: [i32; 12],
    pub username: String,
}

impl Rev235 {
    /// `LoginLog.toNonceString` (queries/logging/LoginLog.java:43-55): each nonce's `Integer.toHexString`, end to end,
    /// the unique key a login of the same nonces is refused on (LoginRequest.java:270-273).
    pub fn nonce_string(&self) -> String {
        self.nonces.iter().map(|n| format!("{:x}", *n as u32)).collect()
    }
}

pub fn rev235(payload: &[u8], length: i32, decrypt: Decrypt) -> R<Option<Rev235>> {
    let mut input = Buf::new(payload);
    let version = version(&mut input, length)?;
    if version <= 204 {
        return Ok(None);
    }
    let n = input.short()? as u16 as usize;
    let rsa = input.bytes(n)?;
    let block = decrypt(rsa)?;
    let mut keys = [0i32; 4];
    for (i, k) in keys.iter_mut().enumerate() {
        *k = int_at(&block, 1 + i * 4)?;
    }
    let mut password = String::new();
    if block.len() >= 37 {
        password = jstr::trim(&jstr::decode_utf8(&block[17..37])).to_string();
    }
    let mut nonces = [0i32; 12];
    for (i, n) in nonces.iter_mut().take(5).enumerate() {
        *n = int_at(&block, 38 + i * 4)?;
    }
    if block.len() < 61 {
        return Err("ArrayIndexOutOfBoundsException".into());
    }
    nonces[5] = (block[58] as i32) << 16 | (block[59] as i32) << 8 | block[60] as i32;
    let n = input.short()? as u16 as usize;
    let xtea = input.bytes(n)?;
    let plain = decrypt_xtea(xtea, &keys);
    for i in 0..6 {
        nonces[i + 6] = int_at(&plain, 1 + i * 4)?;
    }
    let username = if plain.len() >= 25 { jstr::decode_utf8(&plain[25..]) } else { String::new() };
    Ok(Some(Rev235 { version, keys, password, nonces, username }))
}

/// `Crypto.decryptXTEA`: 32 rounds over each whole eight bytes, the rest copied as it is.
pub fn decrypt_xtea(data: &[u8], keys: &[i32; 4]) -> Vec<u8> {
    let delta: u32 = 0x9e37_79b9;
    let mut out = data.to_vec();
    for i in 0..data.len() / 8 {
        let mut v0 = u32::from_be_bytes(data[i * 8..i * 8 + 4].try_into().expect("4"));
        let mut v1 = u32::from_be_bytes(data[i * 8 + 4..i * 8 + 8].try_into().expect("4"));
        let mut sum = delta.wrapping_mul(32);
        for _ in 0..32 {
            v1 = v1.wrapping_sub(
                (((v0 << 4) ^ (v0 >> 5)).wrapping_add(v0))
                    ^ (sum.wrapping_add(keys[((sum >> 11) & 3) as usize] as u32)),
            );
            sum = sum.wrapping_sub(delta);
            v0 = v0.wrapping_sub(
                (((v1 << 4) ^ (v1 >> 5)).wrapping_add(v1)) ^ (sum.wrapping_add(keys[(sum & 3) as usize] as u32)),
            );
        }
        out[i * 8..i * 8 + 4].copy_from_slice(&v0.to_be_bytes());
        out[i * 8 + 4..i * 8 + 8].copy_from_slice(&v1.to_be_bytes());
    }
    out
}

/// `Crypto.encryptXTEA`, as a client enciphers its block; for tests.
pub fn encrypt_xtea(data: &[u8], keys: &[i32; 4]) -> Vec<u8> {
    let delta: u32 = 0x9e37_79b9;
    let mut out = data.to_vec();
    for i in 0..data.len() / 8 {
        let mut v0 = u32::from_be_bytes(data[i * 8..i * 8 + 4].try_into().expect("4"));
        let mut v1 = u32::from_be_bytes(data[i * 8 + 4..i * 8 + 8].try_into().expect("4"));
        let mut sum: u32 = 0;
        for _ in 0..32 {
            v0 = v0.wrapping_add(
                (((v1 << 4) ^ (v1 >> 5)).wrapping_add(v1)) ^ (sum.wrapping_add(keys[(sum & 3) as usize] as u32)),
            );
            sum = sum.wrapping_add(delta);
            v1 = v1.wrapping_add(
                (((v0 << 4) ^ (v0 >> 5)).wrapping_add(v0))
                    ^ (sum.wrapping_add(keys[((sum >> 11) & 3) as usize] as u32)),
            );
        }
        out[i * 8..i * 8 + 4].copy_from_slice(&v0.to_be_bytes());
        out[i * 8 + 4..i * 8 + 8].copy_from_slice(&v1.to_be_bytes());
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rev203 {
    pub version: i32,
    pub keys: [i32; 4],
    pub username: String,
    pub password: String,
}

pub fn rev203(payload: &[u8], length: i32, decrypt: Decrypt) -> R<Option<Rev203>> {
    let mut input = Buf::new(payload);
    let version = version(&mut input, length)?;
    if version <= 177 || version > 204 {
        return Ok(None);
    }
    input.short()?;
    let n = input.remaining();
    let rsa = input.bytes(n)?;
    let plain = decrypt(rsa)?;
    let mut block = Buf::new(&plain);
    block.get()?;
    let mut keys = [0i32; 4];
    for k in keys.iter_mut() {
        *k = block.int()?;
    }
    block.int()?;
    let mut b = String::new();
    loop {
        let c = block.get()?;
        if c == 10 {
            break;
        }
        b.push(c as char);
    }
    let username = jstr::trim(&b).to_string();
    let mut p = String::new();
    while let Ok(c) = block.get() {
        if c == 10 {
            break;
        }
        p.push(c as char);
    }
    Ok(Some(Rev203 { version, keys, username, password: jstr::trim(&p).to_string() }))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rev177 {
    pub version: i32,
    pub username: String,
    pub password: String,
    pub session_id: i32,
    pub errored: bool,
}

pub fn rev177(payload: &[u8], length: i32, decrypt: Decrypt, server_session_id: i32) -> R<Option<Rev177>> {
    let mut input = Buf::new(payload);
    let version = version(&mut input, length)?;
    if !(93..=177).contains(&version) {
        return Ok(None);
    }
    if version > 135 {
        input.short()?;
    }
    let username = usernames::hash_to_username(input.long()?);
    let p = rev177_password(&mut input, decrypt, server_session_id)?;
    input.int()?;
    Ok(Some(Rev177 { version, username, password: p.text, session_id: p.session_id, errored: p.errored }))
}

/// A password as these clients send it, in a login and in a registration alike (LoginPacketHandler.java:323-356,
/// :626-659, :679-713): the 21 characters trimmed; the server's session id, or the first block's when the server had
/// none yet; and whether a block failed, not 15 bytes or not the session id.
#[derive(Debug, Clone, PartialEq)]
pub struct Password {
    pub text: String,
    pub session_id: i32,
    pub errored: bool,
}

/// The three RSA blocks at `input`, each a length byte and the block, held to `server_session_id` (-1 for none yet).
pub fn rev177_password(input: &mut Buf, decrypt: Decrypt, server_session_id: i32) -> R<Password> {
    let mut session = server_session_id;
    let mut errored = false;
    let mut pass = [0u8; 21];
    for i in 0..3 {
        let n = input.get()? as usize;
        let block = input.bytes(n)?;
        let dec = decrypt(block)?;
        if dec.len() < 4 {
            return Err("ArrayIndexOutOfBoundsException".into());
        }
        let mut four = [0u8; 4];
        for (k, x) in four.iter_mut().enumerate() {
            *x = if 4 + k < dec.len() { dec[4 + k] } else { 0 };
        }
        let received = i32::from_be_bytes(four);
        if session == -1 && dec.len() == 15 {
            session = received;
        } else if session != received || dec.len() != 15 {
            errored = true;
        }
        if !errored {
            pass[i * 7..i * 7 + 7].copy_from_slice(&dec[8..15]);
        }
    }
    Ok(Password { text: jstr::trim(&jstr::decode_utf8(&pass)).to_string(), session_id: session, errored })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rev69 {
    pub version: i32,
    pub username: String,
    pub password: String,
}

pub fn rev69(payload: &[u8], length: i32) -> R<Option<Rev69>> {
    let mut input = Buf::new(payload);
    let mut version = version(&mut input, length)?;
    if version == RETRO {
        version = if length == 30 {
            38
        } else if length == 34 {
            61
        } else {
            74
        };
    }
    if version >= 93 || length < 30 {
        return Ok(None);
    }
    let info = payload[0] as i32;
    let info2 = payload[1] as i32;
    let info3 = input.short()? as i32;
    let upper = info << 24 | info2 << 16 | (info3 & 0xFFFF);
    let lower = input.int()?;
    let hash = ((upper as u32 as u64) << 32 | lower as u32 as u64) as i64;
    let username = usernames::hash_to_username(hash);
    let mut password = String::new();
    for _ in 0..20 {
        if input.remaining() == 0 {
            break;
        }
        password.push(signed_char(input.get()?));
    }
    let protocol = input.short()? as i32;
    if length >= 34 {
        input.int()?;
    }
    if length >= 38 {
        input.int()?;
    }
    Ok(Some(Rev69 { version: rev69_version(protocol), username, password: jstr::trim(&password).to_string() }))
}

fn rev69_version(protocol: i32) -> i32 {
    if (61..=5235).contains(&protocol) {
        return protocol;
    }
    match protocol {
        1 => 14,
        2 => 16,
        3 => 23,
        4 => 26,
        5 => 38,
        6 => 39,
        _ => protocol,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Custom {
    pub reconnecting: bool,
    pub version: i32,
    pub username: String,
    pub password: String,
    pub uid: i64,
    pub limits: Vec<u8>,
}

/// A custom client's login packet; None where upstream's handler throws.
pub fn custom(payload: &[u8], decrypt: Decrypt) -> Option<Custom> {
    let mut input = Buf::new(payload);
    let reconnecting = input.get().ok()? as i8 == 1;
    let version = input.int().ok()?;
    let username = jstr::trim(&line(&mut input)).to_string();
    let mut password = String::new();
    if version < 10010 || version == 10069 {
        password = jstr::trim(&line(&mut input)).to_string();
    } else {
        let encryption = input.get().ok()? as i8;
        if encryption == 0 {
            password = jstr::trim(&line(&mut input)).to_string();
        } else if encryption == 1 {
            let n = input.short().ok()? as u16 as usize;
            let block = input.bytes(n).ok()?;
            let login = decrypt(block).ok()?;
            if login.len() >= 20 {
                password = jstr::trim(&jstr::decode_utf8(&login[..20])).to_string();
            }
            let details = input.short().ok()? as u16 as usize;
            if details == 0 {
                return None;
            }
            input.bytes(details).ok()?;
        }
    }
    let uid = input.long().ok()?;
    let limits = payload[payload.len() - input.remaining()..].to_vec();
    Some(Custom { reconnecting, version, username, password, uid, limits })
}

/// `LoginPacketHandler.getString`: bytes up to a newline, each a char, sign included.
pub fn line(input: &mut Buf) -> String {
    let mut b = String::new();
    while input.remaining() > 0 {
        let c = input.get().expect("remaining");
        if c == 10 {
            break;
        }
        b.push(signed_char(c));
    }
    b
}

/// What the world does with a custom client's frame read before its login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreLogin {
    None,
    Configs,
    Login,
    Zero,
    Close,
}

pub fn custom_pre_login(opcode: i32, payload: &[u8], length: i32) -> PreLogin {
    if opcode == 19 && length < 2 {
        return PreLogin::Configs;
    }
    if length <= 10 && opcode != 4 {
        return PreLogin::None;
    }
    match opcode {
        0 => PreLogin::Login,
        4 => PreLogin::Zero,
        8 => {
            let mut at = 0usize;
            for _ in 0..3 {
                while at < payload.len() {
                    at += 1;
                    if payload[at - 1] == 10 {
                        break;
                    }
                }
            }
            if payload.len() - at < 8 { PreLogin::Close } else { PreLogin::Zero }
        }
        2 => PreLogin::Close,
        _ => PreLogin::None,
    }
}

/// The username a login names, as the login request reads it.
pub fn sanitized(username: &str) -> String {
    usernames::sanitize(username)
}
