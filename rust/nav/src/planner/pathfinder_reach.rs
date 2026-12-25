//! `PathfinderReach`, as far as the bakes read it: which walking components an account can get to.

use std::sync::Arc;

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::geometry::{Area, Dest, Point};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::CollisionMap;

use crate::nav_policy::NavPolicy;
use crate::pathfinder::Pathfinder;

/// The component ids, ascending, `account` can get to from `from` under `policy`.
pub fn components(
    pf: &Pathfinder<'_>,
    account: &dyn AccountFacts,
    from: Point,
    policy: &NavPolicy,
) -> Result<Vec<i32>, String> {
    let tiles = representatives(pf.server_data());
    let dests: Vec<Dest> = tiles.iter().map(|&p| Dest::Area(Area::Point(p))).collect();
    let costs = pf.nav().estimate_batch(account, from, &dests, policy)?;
    Ok(costs.iter().enumerate().filter(|(_, c)| **c >= 0).map(|(i, _)| i as i32 + 1).collect())
}

/// One tile of each component, the first in row order, at index `id - 1`. Kept with the world, as Java remembers it
/// for the last map asked about.
pub fn representatives(data: &ServerData) -> Arc<Vec<Point>> {
    struct Representatives(Arc<Vec<Point>>);
    Arc::clone(&data.kept(|d| Representatives(Arc::new(representatives_of(d.collision_map())))).0)
}

fn representatives_of(map: &CollisionMap) -> Vec<Point> {
    let count = map.component_count();
    let mut first = vec![-1; count as usize + 1];
    let width = map.width();
    let mut found = 0;
    let mut y = 0;
    while y < map.height() && found < count {
        for x in 0..width {
            let id = map.component_id(x, y);
            if id > 0 && id <= count && first[id as usize] < 0 {
                first[id as usize] = y * width + x;
                found += 1;
            }
        }
        y += 1;
    }
    // An id with no tile keeps its index with a stand-in.
    (1..=count as usize)
        .map(|id| if first[id] < 0 { Point::of(0, 0) } else { Point::of(first[id] % width, first[id] / width) })
        .collect()
}
