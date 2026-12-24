//! `Group` (model/entity/player/Group.java): the staff ranks' names as chat shows them.

use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::world;
use crate::fault::Result;
use crate::lang::Map;
use fastrsc_server::staff::staff_rules::{ADMIN, DEV, EVENT, MOD, OWNER, SUPER_MOD};

/// `Group.getStaffPrefix` (Group.java:102-104): the rank's sprite, always empty (Group.java:79-100), and its
/// colour where the world shows custom ranks (Group.java:54-77).
pub fn get_staff_prefix(cx: &Cx, _world: World, group_id: i32) -> Result<String> {
    if !world(cx, |w| w.config.custom.want_custom_rank_display) {
        return Ok(String::new());
    }
    Ok(match group_id {
        OWNER => "@dcy@",
        ADMIN => "@gre@",
        SUPER_MOD => "@blu@",
        MOD => "@bl1@",
        DEV => "@red@",
        EVENT => "@eve@",
        _ => "",
    }
    .to_string())
}

/// `Group.GROUP_NAMES` (Group.java:20-32).
pub fn group_names(_cx: &Cx) -> Result<Map<i32, String>> {
    let names = Map::hash();
    for (id, name) in [
        (0, "Owner"),
        (1, "Admin"),
        (2, "Super Moderator"),
        (3, "Moderator"),
        (5, "Developer"),
        (7, "Event"),
        (8, "Player Moderator"),
        (9, "Tester"),
        (10, "User"),
    ] {
        names.put(id, name.to_string());
    }
    Ok(names)
}
