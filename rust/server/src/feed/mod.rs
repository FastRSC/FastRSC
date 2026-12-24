//! The world feed's samples, its encodings and the hosted engine's encoding of them (docs/hosted-engine.md §6,
//! docs/2026-11-24-world-map.md §7.3).

pub mod engine_wire;
pub mod feed_recorder;
pub mod feed_settings;
pub mod feed_tick;
pub mod feed_wire;
#[cfg(feature = "host")]
pub mod map_feed;
#[cfg(feature = "host")]
pub mod own_taps;
#[cfg(feature = "host")]
pub mod world_feed;

pub use engine_wire::EngineWire;
pub use feed_recorder::FeedRecorder;
pub use feed_tick::FeedTick;
