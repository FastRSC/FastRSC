//! A username as the authentic clients name a player on the wire, and the experience ints the clients are sent:
//! what the generators read of `Logins` and `Xp`.

use fastrsc_java::string as jstr;

pub use fastrsc_prelogin::usernames::hash_to_username;

/// `DataConversions.usernameToHash`: the name lower-cased, anything but a letter or a digit a space, trimmed, its
/// first twelve characters in base 37.
pub fn username_to_hash(s: &str) -> i64 {
    let s = jstr::to_lower_case(s);
    let b: Vec<u8> = s
        .encode_utf16()
        .map(|c| match u8::try_from(c) {
            Ok(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => c,
            _ => b' ',
        })
        .collect();
    let start = b.iter().position(|c| *c != b' ').unwrap_or(b.len());
    let end = b.iter().rposition(|c| *c != b' ').map_or(start, |i| i + 1);
    let t = &b[start..end];
    let t = &t[..t.len().min(12)];
    let mut l: i64 = 0;
    for c in t {
        l = l.wrapping_mul(37);
        if c.is_ascii_lowercase() {
            l = l.wrapping_add(1 + i64::from(*c) - 97);
        } else if c.is_ascii_digit() {
            l = l.wrapping_add(27 + i64::from(*c) - 48);
        }
    }
    l
}

/// The largest count an unsigned int holds.
const UNSIGNED_INT_MAX: i64 = 0xFFFF_FFFF;

/// `Xp.authenticWire`: the int an authentic client (177, 203, 235) is sent: each reads it signed and shows a quarter
/// of it, so the largest it shows rightly, `i32::MAX`, past it.
pub fn xp_authentic_wire(xp: i64) -> i32 {
    xp.min(i64::from(i32::MAX)) as i32
}

/// `Xp.customWire`: the int the custom client is sent: it reads it unsigned and keeps a quarter of it
/// (PacketHandler.java:1990, :2214, :2317), so the largest an unsigned int holds past it.
pub fn xp_custom_wire(xp: i64) -> i32 {
    xp.min(UNSIGNED_INT_MAX) as i32
}
