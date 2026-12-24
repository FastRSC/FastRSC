//! An authentic client's registration (`fastrsc.server.login.AuthenticRegisterRequest`).

use fastrsc_prelogin::client_command::signed_char;
use fastrsc_prelogin::login::{self, Buf, Decrypt};
use fastrsc_prelogin::usernames;

/// An authentic client's registration (LoginPacketHandler.java:581-728), its name sanitized as
/// `CharacterCreateRequest`'s constructor does (CharacterCreateRequest.java:38-48).
///
/// `session` is the connection's ordinal. `version` is the client version the answer is translated for: 38 for the
/// packet of 80 bytes and 74 for the one of 32 (LoginPacketHandler.java:601, :615), else the packet's own. `arrival`
/// is the order the pass handed it over in, behind the username in the batch's sort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticRegisterRequest {
    pub session: u32,
    pub username: String,
    pub password: String,
    pub version: i32,
    pub arrival: i64,
}

/// A registration packet as the handler read it.
///
/// `before` is what the handler writes once the packet is read: `00 00` for the packets of 80 and 32 bytes
/// (LoginPacketHandler.java:598, :612), `00` for the RSA layouts (:663, :717). `blocks` is an RSA layout, which is
/// answered UNSUCCESSFUL and closed when it is not queued (:668-671, :722-725); the others are left unanswered then
/// (:600-603, :614-617). `errored` is a password block that failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub request: AuthenticRegisterRequest,
    pub before: &'static [u8],
    pub blocks: bool,
    pub errored: bool,
}

impl AuthenticRegisterRequest {
    /// Reads the packet as the handler does, its layout picked by its length and then its version: 80 bytes are 38's
    /// (the name's hash, the password on 20 bytes, an email on 40, three ints; mudclient38-deob
    /// GameConnection.java:77-95), 32 bytes the layout upstream guesses for 73 to 92 (the hash, the password, an
    /// int), any other a version and then, at 204 and above, the hash, three password blocks and an int (RSC+
    /// AccountManagement.java:89-114) or, at 177 and below, the same with a refer id after the hash past 135
    /// (mudclient177-deob GameConnection.java:301-306). `Err` where what the handler reads past the packet's end
    /// throws, as an empty block does (Crypto.java:91), before anything is written. `Ok(None)` from 178 to 203, which
    /// no branch takes (LoginPacketHandler.java:622, :672). The 80-byte layout's email, which upstream stores with
    /// the account (:601, CharacterCreateRequest.java:295-297), is read and dropped: the store keeps none, as for a
    /// custom client's registration.
    ///
    /// `length` is `Packet.getLength`. `server_session_id` is the connection's session id, -1 while it has none
    /// (:631, :684).
    pub fn parse(
        session: u32,
        payload: &[u8],
        length: i32,
        decrypt_rsa: Decrypt,
        server_session_id: i32,
        arrival: i64,
    ) -> Result<Option<Read>, String> {
        let mut input = Buf::new(payload);
        if length == 80 || length == 32 {
            let username = usernames::hash_to_username(input.long()?);
            let password = fastrsc_java::string::trim(&string(&mut input, 20)).to_string();
            if length == 80 {
                string(&mut input, 40);
                input.int()?;
                input.int()?;
            }
            input.int()?;
            return Ok(Some(Read {
                request: AuthenticRegisterRequest {
                    session,
                    username: usernames::sanitize(&username),
                    password,
                    version: if length == 80 { 38 } else { 74 },
                    arrival,
                },
                before: &[0, 0],
                blocks: false,
                errored: false,
            }));
        }
        let version = i32::from(input.short()? as u16);
        if version > 177 && version < 204 {
            return Ok(None);
        }
        let username = usernames::hash_to_username(input.long()?);
        if version <= 177 && version > 135 {
            input.short()?;
        }
        let password = login::rev177_password(&mut input, decrypt_rsa, server_session_id)?;
        input.int()?;
        Ok(Some(Read {
            request: AuthenticRegisterRequest {
                session,
                username: usernames::sanitize(&username),
                password: password.text,
                version,
                arrival,
            },
            before: &[0],
            blocks: true,
            errored: password.errored,
        }))
    }

    /// The batch's sort key ahead of the arrival: the username.
    pub fn order_key(&self) -> &str {
        &self.username
    }
}

/// `Packet.readString(len)` (Packet.java:189-195): each byte a char, up to `len` of what is left.
fn string(input: &mut Buf, len: usize) -> String {
    let mut s = String::with_capacity(len);
    for _ in 0..len {
        match input.get() {
            Ok(b) => s.push(signed_char(b)),
            Err(_) => break,
        }
    }
    s
}
