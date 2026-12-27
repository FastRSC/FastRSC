//! rsc-map-renderer's `bot-link` (MIT, its notice in `LICENSE` here): a client's links to a world JVM's bot transport,
//! on [`crate::wire`]. The launcher's tunnel and the bot engine's self-hosted mode open their links with it: the
//! links of one session token to one endpoint in a [`pool::LinkPool`], each [`link::BotLink`] carrying channels.

pub mod link;
pub mod pipe;
pub mod pool;
pub mod sync;
pub mod tick;
pub mod tls;
pub mod url;

/// Eight bytes from the system's random source.
pub fn random_u64() -> u64 {
    let mut b = [0u8; 8];
    random_bytes(&mut b);
    u64::from_le_bytes(b)
}

/// Bytes from the system's random source.
#[allow(deprecated)]
pub fn random_bytes(b: &mut [u8]) {
    use rustls::crypto::ring::default_provider;
    default_provider().secure_random.fill(b).expect("the system's random source");
}

#[cfg(test)]
mod tests;
