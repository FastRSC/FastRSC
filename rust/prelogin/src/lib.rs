//! The game's protocol before a login, as the server and the launcher share it (`:prelogin`): a connection's first
//! frames cut by each family's framing, each family's login block, ISAAC, the login codes and the usernames.

#![forbid(unsafe_code)]

pub mod channel_frames;
pub mod client_command;
pub mod codes;
pub mod families;
pub mod frame_reader;
pub mod isaac;
pub mod login;
pub mod rsa;
pub mod usernames;
