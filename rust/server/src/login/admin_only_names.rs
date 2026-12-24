//! Names only an Admin or the operator gives an account (`fastrsc.server.login.AdminOnlyNames`): a registration
//! refuses one as a name not allowed, an import as a reserved name, and a rename by staff below Admin; the
//! operator's tools, told so, and an Admin's `::rename` take one. "shar" is upstream's own: `::bank` and
//! `::quickbank` open the bank for the account of that name below Admin (Event.java:177). A name is one of these
//! when its hash is, as a login and that test compare names, so case, a character outside the name set and the
//! spaces at either end are not told apart.
//! A deliberate deviation (design §2, D-admin-only-names).

use fastrsc_prelogin::usernames::username_to_hash;

/// The names, one per entry.
pub const NAMES: [&str; 1] = ["shar"];

/// Whether `name` is one only an Admin or the operator gives.
pub fn holds(name: &str) -> bool {
    let h = username_to_hash(name);
    NAMES.iter().any(|n| username_to_hash(n) == h)
}
