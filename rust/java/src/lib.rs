//! The JDK 27 behaviour the server's outcomes depend on, held to vectors written by that JDK
//! (`tests/java/Vectors.java`).
//!
//! Text is Rust's `str`: the engine reads inbound bytes as Latin-1 and writes UTF-8, so every string it
//! holds is well-formed, and `str` holds exactly the well-formed Java strings. What Java defines over
//! UTF-16 units (length, `hashCode`, `compareTo`, a format's width) is computed over the units here,
//! and has a `&[u16]` form for the one thing `str` cannot hold, a lone surrogate.

#![forbid(unsafe_code)]

pub mod character;
pub mod concurrent;
pub mod decimal;
pub mod fastutil;
pub mod format;
pub mod hash;
pub mod io;
pub mod map;
mod node;
pub mod number;
pub mod priority_queue;
pub mod properties;
pub mod random;
pub mod regex;
pub mod string;
mod tables;
pub mod tim_sort;
pub mod uri;
pub mod url_encoder;
pub mod zip;

pub use concurrent::{ConcurrentHashMap, ConcurrentHashSet};
pub use hash::JavaHash;
pub use map::{HashMap, HashSet, LinkedHashMap, LinkedHashSet};
pub use random::{Lcg, Random, SplittableRandom, shuffle};
