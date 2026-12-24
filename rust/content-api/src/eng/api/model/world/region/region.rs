//! `Region` (model/world/region/Region.java): one region of the world, the engine's lists of it.

use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::region::region::Region;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result, Throwable};
use crate::lang::List;
use fastrsc_server::model::GameWorld;
use fastrsc_world::map::world_area::{REGION_SIZE, REGIONS_X, REGIONS_Y};

struct At {
    region_x: i32,
    region_y: i32,
}

/// The region of a tile (RegionManager.java:17-19).
pub(crate) fn of(cx: &Cx, x: i32, y: i32) -> Region {
    cx.content().heap.alloc(At { region_x: x / REGION_SIZE, region_y: y / REGION_SIZE })
}

/// `Region.index` (Region.java:66-69): the region's place in the engine's lists, which hold no other.
fn index(cx: &Cx, this: Region) -> Result<i32> {
    let at = cx.content().heap.get::<At>(this.0)?;
    let index = at.region_x * REGIONS_Y + at.region_y;
    if (0..REGIONS_X * REGIONS_Y).contains(&index) {
        Ok(index)
    } else {
        Err(Fault::with(
            Throwable::ArrayIndexOutOfBoundsException,
            format!("Index {index} out of bounds for length {}", REGIONS_X * REGIONS_Y),
        ))
    }
}

/// `Region.getPlayers` (Region.java:27-64): the region's players as they stand now.
pub fn region_get_players(cx: &Cx, this: Region) -> Result<List<Player>> {
    let region = index(cx, this)?;
    let all = world(cx, |w: &mut GameWorld| w.regions.players(&w.players, region));
    Ok(List::from_vec(all.into_iter().map(handles::player).collect()))
}

/// `Region.getGameObject(location, type)` (Region.java:149-156): the first on the tile still there, of the type.
fn object(cx: &Cx, this: Region, location: Point, kind: Option<i32>) -> Result<Option<GameObject>> {
    let region = index(cx, this)?;
    let (x, y) = point::xy(location)?;
    Ok(world(cx, |w: &mut GameWorld| {
        w.regions.objects(region).iter().copied().find(|&o| {
            let o = w.scenery_changes.get(o);
            !o.removed() && o.loc.x == x && o.loc.y == y && kind.is_none_or(|k| o.loc.r#type == k)
        })
    })
    .map(handles::object))
}

/// `Region.getGameObject(location)` (Region.java:136-138): of either type.
pub fn region_get_game_object_point(cx: &Cx, this: Region, location: Point) -> Result<Option<GameObject>> {
    object(cx, this, location, None)
}

/// `Region.getGameObject(location, entity)` (Region.java:144-146): scenery, no boundary.
pub fn region_get_game_object(cx: &Cx, this: Region, location: Point, _entity: Entity) -> Result<Option<GameObject>> {
    object(cx, this, location, Some(0))
}

/// Whether `h` is a region.
pub(crate) fn is(cx: &Cx, h: crate::handle::Handle) -> bool {
    cx.content().heap.try_get::<At>(h).is_some()
}

/// `Region.stringifyEntities` (Region.java:125-133): the title, then each entity's `toString` on a line of its own.
fn stringify(cx: &Cx, title: &str, entities: Vec<crate::handle::Handle>) -> Result<String> {
    let mut sb = format!("{title}:\n");
    for e in entities {
        sb.push('\t');
        sb.push_str(&crate::eng::ext::java::lang::object::to_string(cx, e)?);
        sb.push('\n');
    }
    Ok(sb)
}

/// `Region.toString(debugPlayers, debugNpcs, debugItems, debugObjects)` (Region.java:86-123): each kind asked for, in
/// the engine's order of the region's lists: the players and NPCs in last-move order, the ground items and objects
/// in the order they were registered.
pub fn region_to_string(
    cx: &Cx,
    this: Region,
    debug_players: bool,
    debug_npcs: bool,
    debug_items: bool,
    debug_objects: bool,
) -> Result<String> {
    let region = index(cx, this)?;
    let mut sb = String::new();
    if debug_players {
        let all = world(cx, |w: &mut GameWorld| w.regions.players(&w.players, region));
        sb.push_str(&stringify(cx, "Players", all.into_iter().map(|p| handles::player(p).0).collect())?);
        sb.push('\n');
    }
    if debug_npcs {
        let all = world(cx, |w: &mut GameWorld| {
            let mut all = Vec::new();
            let mut at = w.regions.first_npc(region);
            while let Some(n) = at {
                all.push(n);
                at = w.npc(n).region_next();
            }
            all
        });
        sb.push_str(&stringify(cx, "Npcs", all.into_iter().map(|n| handles::npc(n).0).collect())?);
        sb.push('\n');
    }
    if debug_items {
        let all = world(cx, |w: &mut GameWorld| w.regions.items(region).to_vec());
        sb.push_str(&stringify(cx, "Items", all.into_iter().map(|g| handles::ground_item(g).0).collect())?);
        sb.push('\n');
    }
    if debug_objects {
        let all = world(cx, |w: &mut GameWorld| w.regions.objects(region).to_vec());
        sb.push_str(&stringify(cx, "Objects", all.into_iter().map(|o| handles::object(o).0).collect())?);
        sb.push('\n');
    }
    Ok(sb)
}
