//! `AppearanceRetroConverter` (util/rsc/AppearanceRetroConverter.java).

use crate::cx::Cx;
use crate::fault::Result;

/// `convert(modernId)` (AppearanceRetroConverter.java:156-158): the 38 appearance of a modern id, the engine's map, 0 for
/// none.
pub fn convert(_cx: &Cx, modern_id: i32) -> Result<i32> {
    Ok(fastrsc_server::protocol::rev38::view_generator::retro_appearance(modern_id))
}
