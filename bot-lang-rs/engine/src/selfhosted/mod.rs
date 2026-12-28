//! The engine's self-hosted mode (docs/self-hosted-bots.md §4, `fastrsc-bots`): the player's own bots on their own
//! machine, each a hosted-family channel of a launcher link signed in by the machine's session, its script given what
//! its own client is shown and no more (`ChannelWorld`, D5).

pub mod channels;
pub mod control;
pub mod driver;
pub mod folder;
pub mod hub;
pub mod keep;
pub mod local;
pub mod page;
pub mod scripts;
pub mod signin;
pub mod waits;
pub mod walker_zip;

#[cfg(test)]
mod tests;
