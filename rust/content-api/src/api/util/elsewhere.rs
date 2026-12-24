use crate::api::model::entity::player::player::Player;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreAccountChange;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreChangeOutcome;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreFlagChange;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreRename;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreRenamed;
use crate::ext::fastrsc::server::social::backbone::BackboneAccount;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.Elsewhere`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Elsewhere(pub Handle);
handle!(Elsewhere);
pub fn account(cx: &Cx, _staff: Player, _name: Option<&str>) -> Result<Option<BackboneAccount>> {
    crate::eng::api::util::elsewhere::account(cx, _staff, _name)
}
pub fn ban(
    cx: &Cx,
    _staff: Player,
    _name: &str,
    _minutes: i64,
    _reply: impl Fn(&Cx, String) -> Result<()> + 'static,
) -> Result<()> {
    crate::eng::api::util::elsewhere::ban(cx, _staff, _name, _minutes, _reply)
}
pub fn change(
    cx: &Cx,
    _staff: Player,
    _change: CharacterStoreAccountChange,
    _then: impl Fn(&Cx, CharacterStoreChangeOutcome) -> Result<()> + 'static,
) -> Result<()> {
    crate::eng::api::util::elsewhere::change(cx, _staff, _change, _then)
}
pub fn command(
    cx: &Cx,
    _staff: Player,
    _name: Option<&str>,
    _rank: Option<i32>,
    _banned: Option<i64>,
    _keys: List<CharacterStoreFlagChange>,
    _kick: bool,
    _action: &str,
    _issuer_group: Option<i32>,
    _held_only: bool,
    _lines: List<String>,
) -> Result<CharacterStoreAccountChange> {
    crate::eng::api::util::elsewhere::command(
        cx,
        _staff,
        _name,
        _rank,
        _banned,
        _keys,
        _kick,
        _action,
        _issuer_group,
        _held_only,
        _lines,
    )
}
pub fn is_dev(cx: &Cx, _group: i32) -> Result<bool> {
    crate::eng::api::util::elsewhere::is_dev(cx, _group)
}
pub fn online(cx: &Cx, _staff: Player, _name: Option<&str>) -> Result<bool> {
    crate::eng::api::util::elsewhere::online(cx, _staff, _name)
}
pub fn rename(
    cx: &Cx,
    _staff: Player,
    _r: CharacterStoreRename,
    _lines: List<String>,
    _then: impl Fn(&Cx, CharacterStoreRenamed) -> Result<()> + 'static,
) -> Result<()> {
    crate::eng::api::util::elsewhere::rename(cx, _staff, _r, _lines, _then)
}
pub fn tell_other_characters(cx: &Cx, _staff: Player, _name: &str, _lines: List<String>) -> Result<()> {
    crate::eng::api::util::elsewhere::tell_other_characters(cx, _staff, _name, _lines)
}
