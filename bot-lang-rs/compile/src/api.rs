//! The names a script may use besides its own, from the lab's `lang/api.ts` (build.rs), and the modules it imports them
//! from.

/// How many arguments a name takes, the fewest and the most.
pub type Arity = (u32, u32);

include!(concat!(env!("OUT_DIR"), "/api.rs"));

/// A name's arguments in one of the tables; None when it is not there.
pub fn arity(table: &[(&str, Arity)], name: &str) -> Option<Arity> {
    table.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

/// The module of `bot`, the commands and the types.
pub const BOT_MODULE: &str = "@fastrsc/bot";

/// The module a script imports the library's functions from.
pub const LIBRARY_MODULE: &str = "@fastrsc/library";
