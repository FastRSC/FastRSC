//! A world's randomness: keyed streams, one per (purpose, owner), each a counter under SipHash-2-4.

pub mod purpose;
pub mod sip_hash;
pub mod stream;
pub mod streams;

pub use stream::Stream;
pub use streams::{Row, StreamId, Streams};
