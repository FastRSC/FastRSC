#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.staff.SanctionReach`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SanctionReach(pub Handle);
handle!(SanctionReach);
pub fn line(cx: &Cx, _who: &str, _kind: SanctionReachKind) -> Result<String> {
    crate::eng::ext::fastrsc::server::staff::sanction_reach::line(cx, _who, _kind)
}
pub fn protects(cx: &Cx, _staff_group: i32, _target_group: i32) -> Result<bool> {
    crate::eng::ext::fastrsc::server::staff::sanction_reach::protects(cx, _staff_group, _target_group)
}

/// `fastrsc.server.staff.SanctionReach.Kind`.
java_enum!(SanctionReachKind { BAN, MUTE, IP_BAN, IP_MUTE });
