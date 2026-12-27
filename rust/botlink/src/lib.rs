//! The bot transport's wire (docs/bot-transport.md §3), which a world's links and their clients share: the launcher's
//! bot links (`launcher-rs`) and the world's bot transport (`rust/bot-transport`) frame their bytes with the one
//! codec. [`wire`]'s client side is rsc-map-renderer's `bot-link` `Wire` (MIT, its notice in `LICENSE` here), and
//! [`client`] (feature `client`) its links, which the launcher's tunnel and the bot engine's self-hosted mode share.

#![forbid(unsafe_code)]

#[cfg(feature = "client")]
pub mod client;
pub mod wire;
