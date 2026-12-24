//! rsc-map-renderer's `bot-link` (MIT, its notice in `LICENSE` here): the bot transport's links, as the launcher uses
//! them. Its wire is the crate the world's bot transport shares (`rust/botlink`).

pub mod link;
pub mod pipe;
pub mod pool;
pub mod tick;
pub use fastrsc_botlink::wire;
