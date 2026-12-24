//! `Achievement` (content/achievement/Achievement.java), kept for `TaskPlugin`'s signature: none is ever made.

use crate::api::content::achievement::achievement::Achievement;
use crate::cx::Cx;
use crate::fault::{Fault, Result};

/// `getName` (Achievement.java:11-13).
pub fn achievement_get_name(_cx: &Cx, _this: Achievement) -> Result<String> {
    Err(Fault::from(fastrsc_server::not_built::unreachable(
        "no achievement is loaded (Server.java:427-429), so none has a name to give",
    )))
}
