use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.StoredWrites`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StoredWrites(pub Handle);
handle!(StoredWrites);
pub fn held_elsewhere(cx: &Cx, _staff: Player, _name: Option<&str>) -> Result<bool> {
    crate::eng::api::util::stored_writes::held_elsewhere(cx, _staff, _name)
}
pub fn move_(
    cx: &Cx,
    _staff: Player,
    _player_id: i32,
    _to: Option<Point>,
    _then: impl Fn(&Cx, Written) -> Result<()> + 'static,
) -> Result<()> {
    crate::eng::api::util::stored_writes::move_(cx, _staff, _player_id, _to, _then)
}
pub async fn removals_refused(cx: &Cx, _staff: Player, _name: Option<&str>) -> Result<bool> {
    crate::eng::api::util::stored_writes::removals_refused(cx, _staff, _name).await
}

/// `fastrsc.content.api.util.StoredWrites.Written`.
java_enum!(Written { WRITTEN, HELD, FAILED });
