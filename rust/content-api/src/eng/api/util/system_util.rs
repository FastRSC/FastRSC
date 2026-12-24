//! `SystemUtil` (util/SystemUtil.java).

use crate::cx::Cx;
use crate::fault::Result;

/// `SystemUtil.isEmbedded` (SystemUtil.java:13-15): the world's test capability.
pub fn is_embedded(cx: &Cx) -> Result<bool> {
    Ok(cx.content().embedded.get())
}
