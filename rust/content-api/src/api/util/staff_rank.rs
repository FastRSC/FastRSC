use crate::api::model::entity::player::player::Player;
use crate::ext::fastrsc::server::staff::sanction_reach::SanctionReachKind;
use crate::ext::fastrsc::server::staff::staff_rules::StaffRulesCapability;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.StaffRank`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StaffRank(pub Handle);
handle!(StaffRank);
pub fn holds(cx: &Cx, _staff: Player, _c: StaffRulesCapability) -> Result<bool> {
    crate::eng::api::util::staff_rank::holds(cx, _staff, _c)
}
pub fn in_queue(cx: &Cx, _staff: Player, _command: impl Fn(&Cx) -> Result<()> + 'static) -> Result<()> {
    crate::eng::api::util::staff_rank::in_queue(cx, _staff, _command)
}
pub fn ip_out_of_reach(
    cx: &Cx,
    _staff: Player,
    _kind: SanctionReachKind,
    _host: Option<&str>,
    _end: i64,
    _refuse: impl Fn(&Cx, String) -> Result<()> + 'static,
    _then: impl Fn(&Cx, bool) -> Result<()> + 'static,
) -> Result<()> {
    crate::eng::api::util::staff_rank::ip_out_of_reach(cx, _staff, _kind, _host, _end, _refuse, _then)
}
pub fn item(cx: &Cx, _staff: Player, _item: &str) -> Result<bool> {
    crate::eng::api::util::staff_rank::item(cx, _staff, _item)
}
pub fn mutes_out_of_reach(
    cx: &Cx,
    _staff: Player,
    _usernames: List<String>,
    _end: i64,
    _refuse: impl Fn(&Cx, String) -> Result<()> + 'static,
    _then: impl Fn(&Cx, Set<String>) -> Result<()> + 'static,
) -> Result<()> {
    crate::eng::api::util::staff_rank::mutes_out_of_reach(cx, _staff, _usernames, _end, _refuse, _then)
}
pub fn protects(cx: &Cx, _staff: Player, _username: Option<&str>) -> Result<bool> {
    crate::eng::api::util::staff_rank::protects(cx, _staff, _username)
}
pub fn reaches(
    cx: &Cx,
    _staff: Player,
    _plugin: &str,
    _command: &str,
    _args: Arr<Option<String>>,
    _upstream: bool,
) -> Result<bool> {
    crate::eng::api::util::staff_rank::reaches(cx, _staff, _plugin, _command, _args, _upstream)
}
pub fn sees_ips(cx: &Cx, _staff: Player) -> Result<bool> {
    crate::eng::api::util::staff_rank::sees_ips(cx, _staff)
}
pub fn used(cx: &Cx, _staff: Player, _item: &str, _target: Option<Player>, _what: &[Obj]) -> Result<()> {
    crate::eng::api::util::staff_rank::used(cx, _staff, _item, _target, _what)
}
pub fn user_flag_command(cx: &Cx, _key: Option<&str>) -> Result<Option<String>> {
    crate::eng::api::util::staff_rank::user_flag_command(cx, _key)
}
