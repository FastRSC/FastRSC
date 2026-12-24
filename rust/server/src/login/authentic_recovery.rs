//! An authentic client's RECOVERY_ATTEMPT (`fastrsc.server.login.AuthenticRecovery`).

use fastrsc_java::string as jstr;
use fastrsc_prelogin::login::{Buf, Decrypt};
use fastrsc_prelogin::usernames;

/// An authentic client's RECOVERY_ATTEMPT as upstream's handler reads it (LoginPacketHandler.java:863-938).
///
/// `username` is the name the hash gives, not sanitized, as the handler passes it on (:865-866, :943).
/// `old_password` is the first 20 of the 42 password characters, trimmed (:899), `new_password` the other 22,
/// trimmed (:900). `answers` are the five answers, each its blocks' characters trimmed (:932). `errored` is a block
/// that failed: not 15 bytes, or not the session id, which the handler answers unsuccessful (:942-947).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticRecovery {
    pub username: String,
    pub old_password: String,
    pub new_password: String,
    pub answers: [String; 5],
    pub errored: bool,
}

/// The longest answer a client sends: the 177 client cuts each to 50 characters, as it does the answers it sets
/// (mudclient177-deob mudclient.java:1762, :2602, :2610), so at most eight blocks.
pub const ANSWER_MAX: usize = 50;

/// One decrypted block: the session id it carries, and whether it is the 15 bytes a block is.
struct Block {
    dec: Vec<u8>,
    received: i32,
}

/// One block: its length byte, its bytes, decrypted. `Err` for one that decrypts to fewer than four bytes, as
/// `Arrays.copyOfRange(dec, 4, 8)` throws it.
fn block(input: &mut Buf, decrypt_rsa: Decrypt) -> Result<Block, String> {
    let n = usize::from(input.get()?);
    let dec = decrypt_rsa(input.bytes(n)?)?;
    if dec.len() < 4 {
        return Err(format!("ArrayIndexOutOfBoundsException: arraycopy: length -{} is negative", 4 - dec.len()));
    }
    let mut four = [0u8; 4];
    for (k, x) in four.iter_mut().enumerate() {
        *x = dec.get(4 + k).copied().unwrap_or(0);
    }
    Ok(Block { dec, received: i32::from_be_bytes(four) })
}

impl AuthenticRecovery {
    /// Reads the packet as the handler does: the name's hash, the random.dat int, six RSA blocks of the two passwords
    /// held to `server_session_id` (-1 for none yet, the first block of 15 bytes giving it), then five answers, each
    /// a length and its blocks, each block a length byte and its bytes. `Err` where what the handler reads past the
    /// end throws, as does an empty block or one that decrypts to fewer than four bytes.
    ///
    /// `Ok(None)` for an answer longer than [`ANSWER_MAX`], read no further: such a packet is closed unanswered, as
    /// one whose read throws, a deliberate deviation (design §2, D-login-read-rate).
    pub fn read(
        payload: &[u8],
        decrypt_rsa: Decrypt,
        server_session_id: i32,
    ) -> Result<Option<AuthenticRecovery>, String> {
        let mut input = Buf::new(payload);
        let username = usernames::hash_to_username(input.long()?);
        input.int()?;
        let mut session = server_session_id;
        let mut errored = false;
        let mut passwords = [0u8; 42];
        for i in 0..6 {
            let b = block(&mut input, decrypt_rsa)?;
            if session == -1 && b.dec.len() == 15 {
                session = b.received;
            } else if session != b.received || b.dec.len() != 15 {
                errored = true;
            }
            if !errored {
                passwords[i * 7..i * 7 + 7].copy_from_slice(&b.dec[8..15]);
            }
        }
        let old_password = jstr::trim(&jstr::decode_utf8(&passwords[..20])).to_string();
        let new_password = jstr::trim(&jstr::decode_utf8(&passwords[20..])).to_string();
        let mut answers: [String; 5] = Default::default();
        for answer in answers.iter_mut() {
            let length = usize::from(input.get()?);
            if length > ANSWER_MAX {
                return Ok(None);
            }
            let blocks = length.div_ceil(7);
            let mut data = vec![0u8; blocks * 7];
            for j in 0..blocks {
                let b = block(&mut input, decrypt_rsa)?;
                if session != b.received || b.dec.len() != 15 {
                    errored = true;
                }
                if !errored {
                    data[j * 7..j * 7 + 7].copy_from_slice(&b.dec[8..15]);
                }
            }
            *answer = jstr::trim(&jstr::decode_utf8(&data)).to_string();
        }
        Ok(Some(AuthenticRecovery { username, old_password, new_password, answers, errored }))
    }
}
