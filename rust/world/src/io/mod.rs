//! The archive formats the data root's files come in.

pub mod bzip2;
pub mod gzip;
mod inflate;
pub mod zip;

/// The whole of a raw deflate stream, as an `InflaterInputStream` over it reads to its end: `Err(None)` for a stream
/// cut short, `Err` with zlib's message for one that is damaged.
pub fn inflate_all(stream: &[u8]) -> Result<Vec<u8>, Option<&'static str>> {
    let inflated = inflate::inflate(stream, None, None);
    match inflated.end {
        inflate::End::Finished | inflate::End::Full => Ok(inflated.out),
        inflate::End::Truncated => Err(None),
        inflate::End::Damaged(message) => Err(Some(message)),
    }
}
