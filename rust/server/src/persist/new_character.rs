//! `fastrsc.server.persist.NewCharacter`.

/// A new account: registered (CharacterCreateRequest.java:200-204, GameDatabase.java:354-400), or one the test
/// capability creates at its first login, as the reference's `auto_create_accounts` does (reference
/// GameDatabase.java:410-420). Stats at their minimum levels; the rest the players table's defaults
/// (core.sqlite:234-275) but for what is given here. `password` is a bcrypt hash, or plain for an auto-created
/// account; `last_login` game-time seconds, 0 for a registered account, whose first login places it and opens the
/// appearance screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewCharacter {
    pub username: String,
    pub password: String,
    pub creation_ip: String,
    pub last_ip: String,
    pub group_id: i32,
    pub x: i32,
    pub y: i32,
    pub created_at: i64,
    pub last_login: i64,
    pub level: Vec<i32>,
    pub xp: Vec<i32>,
}
