//! `ViewArea` (model/ViewArea.java): what a mob has in view, the engine's regions read.

use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::view_area::ViewArea;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::List;
use fastrsc_server::model::{GameWorld, MobRef, NpcId};
use fastrsc_server::view;

/// The view of `m`.
pub(crate) fn of(m: MobRef) -> ViewArea {
    match m {
        MobRef::Player(p) => handles::part(handles::player(p), Tag::ViewArea),
        MobRef::Npc(n) => ViewArea(handles::make(Tag::NpcViewArea, u64::from(n.0))),
    }
}

fn mob(this: ViewArea) -> Result<MobRef> {
    if handles::is(this.0, Tag::ViewArea) {
        Ok(MobRef::Player(handles::part_owner(this.0)))
    } else if handles::is(this.0, Tag::NpcViewArea) {
        Ok(MobRef::Npc(NpcId(handles::payload(this.0) as u32)))
    } else {
        Err(Fault::null())
    }
}

/// `ViewArea.getGameObjectsInView` (ViewArea.java:20-22), the engine's.
pub fn view_area_get_game_objects_in_view(cx: &Cx, this: ViewArea) -> Result<List<GameObject>> {
    let m = mob(this)?;
    let all = world(cx, |w: &mut GameWorld| view::objects_in_view(w, m));
    Ok(List::from_vec(all.into_iter().map(handles::object).collect()))
}

/// `ViewArea.getNpcsInView` (the facade's ViewArea.java:40-53), the engine's `getLocalNpcs`.
pub fn view_area_get_npcs_in_view(cx: &Cx, this: ViewArea) -> Result<List<Npc>> {
    let m = mob(this)?;
    let all = world(cx, |w: &mut GameWorld| {
        let at = w.mob(m);
        view::npcs_in_view_of(w, at.x, at.y)
    });
    Ok(List::from_vec(all.into_iter().map(handles::npc).collect()))
}

/// `ViewArea.getPlayersInView` (ViewArea.java:32-34), the engine's.
pub fn view_area_get_players_in_view(cx: &Cx, this: ViewArea) -> Result<List<Player>> {
    let m = mob(this)?;
    let all = world(cx, |w: &mut GameWorld| {
        let at = w.mob(m);
        view::players_in_view(w, at.x, at.y)
    });
    Ok(List::from_vec(all.into_iter().map(handles::player).collect()))
}

/// `ViewArea.getGameObject(location)` (ViewArea.java:36-43): the first in view on the tile that is not a boundary.
pub fn view_area_get_game_object_point(cx: &Cx, this: ViewArea, location: Option<Point>) -> Result<Option<GameObject>> {
    let m = mob(this)?;
    let (x, y) = point::xy(location.ok_or_else(Fault::null)?)?;
    Ok(world(cx, |w: &mut GameWorld| view::object_in_view(w, m, x, y, false, 0)).map(handles::object))
}

/// `ViewArea.getGameObject(id, x, y)` (ViewArea.java:45-52).
pub fn view_area_get_game_object(cx: &Cx, this: ViewArea, id: i32, x: i32, y: i32) -> Result<Option<GameObject>> {
    let m = mob(this)?;
    Ok(world(cx, |w: &mut GameWorld| view::object_of_id_in_view(w, m, id, x, y)).map(handles::object))
}

/// `ViewArea.getGroundItem(location)` (ViewArea.java:67-74): the first item in view on the tile; the items in view
/// are those of the visible regions within the view distance by the 8-tile grid (the facade's ViewArea.java:80-92).
pub fn view_area_get_ground_item(cx: &Cx, this: ViewArea, location: Point) -> Result<Option<GroundItem>> {
    let m = mob(this)?;
    let (x, y) = point::xy(location)?;
    let found = world(cx, |w: &mut GameWorld| {
        let view_distance = w.config.client.view_distance;
        let (mx, my) = (w.mob(m).x, w.mob(m).y);
        let mut regions = [0; 4];
        let n = view::visible_regions(view_distance, mx, my, &mut regions);
        regions[..n].iter().flat_map(|r| w.regions.items(*r).iter().copied()).find(|g| {
            let g = w.ground.get(*g);
            let (dx, dy) = ((g.x >> 3) - (mx >> 3), (g.y >> 3) - (my >> 3));
            dx.abs() <= view_distance && dy.abs() <= view_distance && g.x == x && g.y == y
        })
    });
    Ok(found.map(handles::ground_item))
}
