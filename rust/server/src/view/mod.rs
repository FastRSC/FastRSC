//! The view: what each player's client is told is around it, upstream's `GameStateUpdater`, and what the engine's
//! other parts read of who sees whom.

pub mod in_view;
pub mod local_npcs;
pub mod local_players;
pub mod local_set;
pub mod overheads;
pub mod player_view;
pub mod view_seed;
pub mod view_updater;

pub use player_view::PlayerView;
pub use view_updater::ViewUpdater;

use crate::fault::Fault;
use crate::model::{GameWorld, ItemId, MobRef, NpcId, ObjectId, Player, PlayerId, regions};

/// `Formulae.getCombatlevel(mob, maxStats, false)` on any mob's maxima: an NPC's are its `maxStatsMob`.
pub fn combat_level(world: &GameWorld, s: &[i32]) -> Result<i32, Fault> {
    if world.config.retro.divided_good_evil {
        return Err(Fault::not_built("divided good and evil skills are not modelled"));
    }
    Ok(combat_level_masked(s, world.config.game.combat_level_non_melee_mask))
}

/// `Formulae.getCombatlevel` on max levels `s` in the authentic skill order, not special, with the conf's
/// `combat_level_non_melee_mask` (ranged 1, magic 2, prayer 4) (Formulae.java:400-443).
pub fn combat_level_masked(s: &[i32], mask: i32) -> i32 {
    let ranged = mask & 1;
    let magic = (mask & 2) >> 1;
    let prayer = (mask & 4) >> 2;
    let attack = f64::from(s[0].wrapping_add(s[2]));
    let defense = f64::from(s[1].wrapping_add(s[3]));
    let mut mage = f64::from(s[5].wrapping_mul(prayer).wrapping_add(s[6].wrapping_mul(magic)));
    mage /= 8.0;
    let range = f64::from(s[4].wrapping_mul(ranged));
    let level =
        if attack < range * 1.5 { (2.0 * defense + 3.0 * range) / 8.0 + mage } else { (attack + defense) / 4.0 + mage };
    level.floor() as i32
}

/// `Point.withinRange`: the truncated Euclidean distance (Point.java:210-217, :408-410), in integers: the floor of the
/// square root of `s` is at most `radius` exactly when `s < (radius + 1)²`.
pub fn within_range(x1: i32, y1: i32, x2: i32, y2: i32, radius: i32) -> bool {
    if radius < 0 {
        return false;
    }
    let dx = i64::from(x1) - i64::from(x2);
    let dy = i64::from(y1) - i64::from(y2);
    let r = i64::from(radius) + 1;
    dx * dx + dy * dy < r * r
}

/// The regions a mob at (`x`, `y`) sees: its own, the one beside it on each axis whose edge is within the view
/// distance (in eighths), then the corner: (0,0), (0,dy), (dx,0), (dx,dy). How many of `a` were set.
pub fn visible_regions(view_distance: i32, x: i32, y: i32, a: &mut [i32; 4]) -> usize {
    let view = view_distance << 3;
    let rx = x / 48;
    let ry = y / 48;
    let ox = x % 48;
    let oy = y % 48;
    let dx = if ox <= view {
        -1
    } else if 48 - ox <= view {
        1
    } else {
        0
    };
    let dy = if oy <= view {
        -1
    } else if 48 - oy <= view {
        1
    } else {
        0
    };
    let mut n = 0;
    let mut add = |rx: i32, ry: i32| {
        let r = regions::region_at(rx, ry);
        if r >= 0 {
            a[n] = r;
            n += 1;
        }
    };
    add(rx, ry);
    if dy != 0 {
        add(rx, ry + dy);
    }
    if dx != 0 {
        add(rx + dx, ry);
        if dy != 0 {
            add(rx + dx, ry + dy);
        }
    }
    n
}

/// `RegionManager.getLocalPlayers` (RegionManager.java:50-60), around a mob at (`x`, `y`): the players in its
/// visible regions within view range, in their regions' last-move order.
pub fn add_players_in_view(world: &GameWorld, x: i32, y: i32, out: &mut Vec<PlayerId>) {
    let view_distance = world.config.client.view_distance;
    let mut seen = [0; 4];
    let n = visible_regions(view_distance, x, y, &mut seen);
    for &region in &seen[..n] {
        let mut at = world.regions.first_player(region);
        while let Some(id) = at {
            let q = world.player(id);
            if within_range(q.mob.x, q.mob.y, x, y, view_distance * 8 - 1) {
                out.push(id);
            }
            at = q.region_next;
        }
    }
}

/// [`add_players_in_view`] as a list of its own.
pub fn players_in_view(world: &GameWorld, x: i32, y: i32) -> Vec<PlayerId> {
    let mut out = Vec::new();
    add_players_in_view(world, x, y, &mut out);
    out
}

/// `Player.hasHigherRankThan` (Player.java:3667-3677): above any non-player, else a lower group id.
fn higher_rank_than(world: &GameWorld, p: PlayerId, observer: MobRef) -> bool {
    match observer {
        MobRef::Player(obs) => world.player(p).group_id < world.player(obs).group_id,
        MobRef::Npc(_) => true,
    }
}

/// `Player.isInvisibleTo`: invisible and of higher rank (Player.java:3667-3696); to anything but a player, any
/// invisible player is.
pub fn invisible_to(world: &GameWorld, p: PlayerId, observer: MobRef) -> bool {
    higher_rank_than(world, p, observer) && world.player(p).cache_bool("invisible", false)
}

/// `Player.isInvulnerableTo` (Player.java:3704-3713).
pub fn invulnerable_to(world: &GameWorld, p: PlayerId, observer: MobRef) -> bool {
    higher_rank_than(world, p, observer) && world.player(p).cache_bool("invulnerable", false)
}

/// `NpcId.BIGGUM_FLODROT`, `NpcId.ASH` and `ItemId.BIGGUM_FLODROT`'s item.
const BIGGUM_NPC: i32 = 826;
const ASH: i32 = 835;
const BIGGUM_ITEM: i32 = 1553;

/// `Npc.isInvisibleTo` (Npc.java:867-893): on a world with invisible NPCs, Biggum Flodrot but to a player of a Combat Odyssey
/// prestige who holds none of his item, and Ash to a player whose Army of Obscurity is over; never to an admin.
pub fn npc_invisible_to(world: &GameWorld, n: NpcId, p: PlayerId) -> bool {
    let config = &world.config;
    if !config.custom.want_invisible_npcs {
        return false;
    }
    let player = world.player(p);
    if player.is_admin() {
        return false;
    }
    let id = world.npc(n).id;
    if config.custom.want_combat_odyssey && id == BIGGUM_NPC {
        let prestige = player.cache_int("co_prestige", 0);
        let has = player.inventory.iter().any(|i| i.id() == BIGGUM_ITEM)
            || player.equipment.iter().flatten().any(|i| i.id() == BIGGUM_ITEM)
            || player.bank.iter().any(|i| i.id() == BIGGUM_ITEM);
        return !(prestige >= 1 && !has);
    }
    if config.events.army_of_obscurity && id == ASH {
        return player.cache_int("army_of_obscurity", 0) == -1;
    }
    false
}

/// `Formulae.getCombatlevel` of a player, on its maxima.
pub fn player_combat_level(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    combat_level(world, &world.player(p).max_level)
}

/// `Point.withinGridRange`: the 8-tile cells within `radius` of each other (Point.java:219-225).
pub fn within_grid(x1: i32, y1: i32, x2: i32, y2: i32, radius: i32) -> bool {
    let dx = (x1 >> 3) - (x2 >> 3);
    let dy = (y1 >> 3) - (y2 >> 3);
    dx <= radius && dx >= -radius && dy <= radius && dy >= -radius
}

/// `Player.getIcon` (Player.java:3519-3554): an admin's chosen icon, else the rank's.
pub fn icon(world: &GameWorld, p: &Player) -> i32 {
    if p.preferred_icon != -1 && p.is_admin() {
        return p.preferred_icon;
    }
    if world.config.custom.want_custom_rank_display {
        if p.is_admin() {
            return 0x0100_FF00;
        }
        if p.is_mod() {
            return 0x0100_00FF;
        }
        if p.group_id == 5 {
            return 0x01FF_0000;
        }
        if p.group_id == 7 {
            return 0x014D_33BD;
        }
        if p.is_player_mod() {
            return 0x03FF_FFFF;
        }
        return 0;
    }
    if p.is_admin() {
        return 0x02FF_FFFF;
    }
    if p.is_mod() || p.is_player_mod() {
        return 0x03FF_FFFF;
    }
    0
}

/// `Player.getIconAuthentic` (Player.java:3557-3587): the icon an admin, a moderator, a developer or an event runner
/// chose, or one a player moderator chose that is not the admin's crown, as a byte; else the crown (2) for the first
/// four, the player moderator's (1), else none.
pub fn icon_authentic(p: &Player) -> i32 {
    let g = p.group_id;
    let staff = (0..=3).contains(&g) || g == 5 || g == 7;
    if p.preferred_icon != -1 {
        let chosen = i32::from((p.preferred_icon & 0xFF) as u8 as i8);
        if staff || g == 8 && chosen != 2 {
            return chosen;
        }
    }
    if staff {
        return 2;
    }
    if g == 8 { 1 } else { 0 }
}

/// `RegionManager.getLocalNpcs` (RegionManager.java:68-78).
pub fn npcs_in_view(world: &GameWorld, p: PlayerId) -> Vec<NpcId> {
    npcs_in_view_of(world, world.player(p).mob.x, world.player(p).mob.y)
}

/// `RegionManager.getLocalNpcs` (RegionManager.java:68-78) of whatever stands on the tile.
pub fn npcs_in_view_of(world: &GameWorld, x: i32, y: i32) -> Vec<NpcId> {
    let view_distance = world.config.client.view_distance;
    let mut seen = [0; 4];
    let n = visible_regions(view_distance, x, y, &mut seen);
    let mut out = Vec::new();
    for &region in &seen[..n] {
        let mut at = world.regions.first_npc(region);
        while let Some(id) = at {
            let q = world.npc(id);
            if within_range(q.mob.x, q.mob.y, x, y, view_distance * 8 - 1) {
                out.push(id);
            }
            at = q.region_next();
        }
    }
    out
}

/// `ViewArea.getVisibleGroundItem(id, tile, player)` (ViewArea.java:76-83) of `viewer`'s view
/// (`RegionManager.getLocalGroundItems`, RegionManager.java:102-112): over its visible regions, in their order, the
/// first item of the id on the tile that `p` can see, or with no `p` that every player can
/// ([`view_updater::item_visible_from`]).
pub fn visible_ground_item(
    world: &GameWorld,
    viewer: MobRef,
    p: Option<PlayerId>,
    id: i32,
    x: i32,
    y: i32,
) -> Result<Option<ItemId>, Fault> {
    let view_distance = world.config.client.view_distance;
    let (vx, vy) = (world.mob(viewer).x, world.mob(viewer).y);
    if !within_grid(x, y, vx, vy, view_distance) {
        return Ok(None);
    }
    let mut at = [0; 4];
    let n = visible_regions(view_distance, vx, vy, &mut at);
    if !at[..n].contains(&regions::region_of(x, y)) {
        return Ok(None);
    }
    // Every item on the tile lies in the tile's region, so the walk of the regions finds the first of the tile's own
    // items, in the order of placing, that passes.
    for &item in world.ground.at(x, y) {
        let g = world.ground.get(item);
        if g.x == x && g.y == y && g.id == id && !view_updater::item_invisible_to(world, g, p.map(|p| world.player(p)))?
        {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// The first object of [`objects_in_view`], in its order, on the tile: a boundary with direction `dir` when
/// `boundary`, else one that is not a boundary; none for none. No list is made.
pub fn object_in_view(world: &GameWorld, p: MobRef, x: i32, y: i32, boundary: bool, dir: i32) -> Option<ObjectId> {
    first_object_in_view(world, p, |w| {
        w.x() == x && w.y() == y && if boundary { w.direction() == dir && w.r#type() != 0 } else { w.r#type() != 1 }
    })
}

/// The first object of [`objects_in_view`], in its order, of the id on the tile; none for none. No list is made.
pub fn object_of_id_in_view(world: &GameWorld, p: MobRef, id: i32, x: i32, y: i32) -> Option<ObjectId> {
    first_object_in_view(world, p, |w| w.id() == id && w.x() == x && w.y() == y)
}

fn first_object_in_view(
    world: &GameWorld,
    p: MobRef,
    wanted: impl Fn(&crate::model::WorldObject) -> bool,
) -> Option<ObjectId> {
    let view_distance = world.config.client.view_distance;
    let (px, py) = (world.mob(p).x, world.mob(p).y);
    let mut at = [0; 4];
    let n = visible_regions(view_distance, px, py, &mut at);
    for &region in &at[..n] {
        for &id in world.regions.objects(region) {
            let w = world.scenery_changes.get(id);
            if wanted(w) && within_grid(w.x(), w.y(), px, py, view_distance) {
                return Some(id);
            }
        }
    }
    None
}

/// `RegionManager.getLocalObjects` (RegionManager.java:80-100).
pub fn objects_in_view(world: &GameWorld, p: MobRef) -> Vec<ObjectId> {
    let view_distance = world.config.client.view_distance;
    let (px, py) = (world.mob(p).x, world.mob(p).y);
    let mut at = [0; 4];
    let n = visible_regions(view_distance, px, py, &mut at);
    let mut out = Vec::new();
    for &region in &at[..n] {
        for &id in world.regions.objects(region) {
            let w = world.scenery_changes.get(id);
            if within_grid(w.x(), w.y(), px, py, view_distance) {
                out.push(id);
            }
        }
    }
    out
}
