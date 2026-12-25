//! `openrsc.nav.transports.SpiritTreeRoutes`.

use std::sync::Arc;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::every_placement::every_scenery;
use crate::transports::spec::object_teleport::menu_object_from;
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;

registry_enum! {
    /// The spirit trees, one constant per journey (a kind of tree and one of its destinations), each derived from
    /// every placement of its tree. The stronghold tree takes the Grand Tree quest and the others Tree Gnome
    /// Village. Every tree destroys a carried plague sample on the way, so none is offered to a player carrying one.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/SpiritTrees.java#L29>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/SpiritTrees.java#L70>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/SpiritTrees.java#L110>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/SpiritTrees.java#L136>.
    pub enum SpiritTreeRoutes: Registry::SpiritTreeRoutes {
        STRONGHOLD_TO_KHAZARD => big(scenery_id::STRONGHOLD_SPIRIT_TREE, 0, 1, 629, 629, "khazard"),
        STRONGHOLD_TO_VARROCK => big(scenery_id::STRONGHOLD_SPIRIT_TREE, 0, 1, 161, 453, "varrock"),
        STRONGHOLD_TO_VILLAGE => big(scenery_id::STRONGHOLD_SPIRIT_TREE, 0, 1, 656, 694, "village"),

        VILLAGE_TO_KHAZARD => big(scenery_id::SPIRIT_TREE, -1, 0, 629, 629, "khazard"),
        VILLAGE_TO_VARROCK => big(scenery_id::SPIRIT_TREE, -1, 0, 161, 453, "varrock"),
        VILLAGE_TO_STRONGHOLD => big(scenery_id::SPIRIT_TREE, -1, 0, 703, 487, "stronghold"),

        YOUNG_TO_VILLAGE => young(1, 0),
    }
}

const WHERE: &str = "where can i go";
const BIG_COST: i32 = 330;
const YOUNG_COST: i32 = 200;
const VILLAGE_DEST_X: i32 = 658;
const VILLAGE_DEST_Z: i32 = 695;

// (dx, dz) is the entry tile's offset from the tree's own tile.
fn big(tree: i32, dx: i32, dz: i32, dest_x: i32, dest_z: i32, keyword: &'static str) -> Spec {
    let quest = if tree == scenery_id::STRONGHOLD_SPIRIT_TREE {
        Prereq::fact(Fact::quest_complete(QuestId::GRAND_TREE.id()))
    } else {
        Prereq::fact(Fact::quest_complete(QuestId::TREE_GNOME_VILLAGE.id()))
    };
    let gate = Prereq::all(&[quest, keeps_the_sample()]);
    Arc::new(every_scenery(tree, move |p| {
        vec![menu_object_from(
            tree,
            p.x,
            p.z,
            p.x + dx,
            p.z + dz,
            dest_x,
            dest_z,
            gate.clone(),
            BIG_COST,
            None,
            &[&[WHERE], &[keyword]],
        )]
    }))
}

fn keeps_the_sample() -> Prereq {
    Prereq::fact(Fact::not_carrying(item_id::PLAGUE_SAMPLE))
}

fn young(dx: i32, dz: i32) -> Spec {
    let id = scenery_id::YOUNG_SPIRIT_TREE;
    let gate = Prereq::all(&[Prereq::fact(Fact::quest_complete(QuestId::TREE_GNOME_VILLAGE.id())), keeps_the_sample()]);
    Arc::new(every_scenery(id, move |p| {
        vec![menu_object_from(
            id,
            p.x,
            p.z,
            p.x + dx,
            p.z + dz,
            VILLAGE_DEST_X,
            VILLAGE_DEST_Z,
            gate.clone(),
            YOUNG_COST,
            None,
            &[&["yes"]],
        )]
    }))
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for r in SpiritTreeRoutes::VALUES {
        out.extend(r.expand(env));
    }
    out
}
