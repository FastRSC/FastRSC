//! What upstream's parsers read beyond the packet: the player's state at parse time, the world's flags, the RSA key.

use super::inbound::Op;
use super::jag_words::JagWords;
use crate::fault::Fault;

pub trait ParseContext {
    /// `player.isLoggedIn()`: opcodes 4 and 8 (PayloadCustomParser.java:312-325).
    fn logged_in(&self) -> bool;

    /// A duel decline is possible: opcode 197 (PayloadCustomParser.java:326-334).
    fn duel_declinable(&self) -> bool;

    /// `WANT_BANK_NOTES`.
    fn want_bank_notes(&self) -> bool;

    /// `WANT_DROP_X`.
    fn want_drop_x(&self) -> bool;

    /// `WANT_EQUIPMENT_TAB`.
    fn want_equipment_tab(&self) -> bool;

    /// `Crypto.decryptRSA` over the login pair: the authentic security blocks. An error where it throws.
    fn decrypt_rsa(&self, block: &[u8]) -> Result<Vec<u8>, Fault>;

    /// The player may ask for this security change now, CHANGE_PASS or SET_RECOVERY (D-change-password-rate): when
    /// not, an authentic client's RSA blocks are read past undeciphered, as the handler refuses the packet anyway.
    fn security_change_allowed(&self, _op: Op) -> bool {
        true
    }

    /// `player.sessionId`: the session id a client of 93 to 177 logged in with, which its security blocks carry
    /// (Payload177Parser.java:555, LoginPacketHandler.java:389); 0 for any other.
    fn session_id(&self) -> i32 {
        0
    }

    /// The jag words a 115 client's chat is decoded with (Payload115Parser.java:688, :796).
    fn jag_words(&self) -> &JagWords {
        &super::jag_words::NONE
    }
}
