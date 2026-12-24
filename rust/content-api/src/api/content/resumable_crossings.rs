use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.ResumableCrossings`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ResumableCrossings(pub Handle);
handle!(ResumableCrossings);
pub fn crossed(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::content::resumable_crossings::crossed(cx, _player)
}
pub fn reached(cx: &Cx, _player: Option<Player>, _crossing: Crossing, _step: i32) -> Result<()> {
    crate::eng::api::content::resumable_crossings::reached(cx, _player, _crossing, _step)
}
pub fn reached_player_crossing_i32_point(
    cx: &Cx,
    _player: Option<Player>,
    _crossing: Crossing,
    _step: i32,
    _place: Option<Point>,
) -> Result<()> {
    crate::eng::api::content::resumable_crossings::reached_player_crossing_i32_point(
        cx, _player, _crossing, _step, _place,
    )
}

/// `fastrsc.content.api.content.ResumableCrossings.Crossing`.
java_enum!(Crossing {
    LAVA_TO_DUNGEON,
    LAVA_TO_KING_BLACK_DRAGON,
    WILDERNESS_LEDGE,
    GLIDER_TO_KARAMJA,
    GLIDER_TO_VARROCK,
    GLIDER_TO_AL_KHARID,
    GLIDER_TO_WHITE_WOLF_MOUNTAIN,
    GLIDER_CRASH_IN_KARAMJA,
    GLIDER_TO_STRONGHOLD,
    SHILO_RAFT,
    SHILO_FISSURE_FALL,
    BERVIRIUS_HANDHOLDS_FALL,
    SHILO_BRIDGE_FALL,
    UNDERGROUND_PASS_GRILL_TRAP,
    UNDERGROUND_PASS_SWINGING_PASSAGE
});

/// `fastrsc.content.api.content.ResumableCrossings.Resumer`.
pub trait Resumer {
    /// The crossings it runs.
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>>;
    /// {@code crossing} run on from {@code step} in {@code script}; {@code place} the record's, null for none.
    fn resume<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Option<Player>,
        _crossing: Crossing,
        _step: i32,
        _place: Point,
    ) -> ScriptFuture<'a, ()>;
}
