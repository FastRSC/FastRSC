//! The bot transport's links, as the launcher uses them: `rust/botlink`'s client, which the bot engine's self-hosted
//! mode shares, on the wire the world's bot transport shares.

pub use fastrsc_botlink::client::{link, pipe, pool, tick};
pub use fastrsc_botlink::wire;
