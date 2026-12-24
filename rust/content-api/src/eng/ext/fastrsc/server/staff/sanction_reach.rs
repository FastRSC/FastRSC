//! `SanctionReach` (fastrsc/server/staff/SanctionReach.java), the engine's.

use crate::cx::Cx;
use crate::ext::fastrsc::server::staff::sanction_reach::SanctionReachKind;
use crate::fault::Result;
use fastrsc_server::staff::sanction_reach::{self, Kind};

/// `SanctionReach.line`.
pub fn line(_cx: &Cx, who: &str, kind: SanctionReachKind) -> Result<String> {
    Ok(sanction_reach::line(who, Kind::VALUES[kind.ordinal() as usize]))
}

/// `SanctionReach.protects`.
pub fn protects(_cx: &Cx, staff_group: i32, target_group: i32) -> Result<bool> {
    Ok(sanction_reach::protects(staff_group, target_group))
}
