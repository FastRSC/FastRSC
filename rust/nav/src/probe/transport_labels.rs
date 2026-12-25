//! `openrsc.nav.probe.TransportLabels`: what a map calls a transport, such as "Climb down" or "Open, heading east": the
//! menu verb the game shows on the thing used, then which way the crossing goes. Derived from a declarative
//! transport's engagement and geometry. A scenery or boundary's own name is left out.

use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::FLOOR_HEIGHT;
use fastrsc_java::{character, string};

use crate::transport::Transport;
use crate::transports::engage_spec::{Action, BespokeScript, ItemSelector, Target};

// Past this many tiles a compass point would read as a claim about a place.
const COMPASS_RANGE: i32 = 24;

const UNDERGROUND: i32 = 3;

/// Java's string concatenation of a string that may be null.
fn or_null(s: Option<&str>) -> &str {
    s.unwrap_or("null")
}

/// Never empty: a transport whose engagement names no verb is labelled by its [`Transport::name`].
pub fn of(t: &dyn Transport, defs: &ServerData) -> String {
    let Some(action) = action(t, defs) else {
        return t.name().to_string();
    };
    match heading(t, &action) {
        None => action,
        Some(heading) => format!("{action}, {heading}"),
    }
}

fn action(t: &dyn Transport, defs: &ServerData) -> Option<String> {
    let spec = t.engage_spec()?;
    match &spec.action {
        Action::Interact(command) => command_of(&spec.target, *command, defs),
        Action::NpcCommand(command) => {
            let Target::Npcs(npcs) = &spec.target else {
                panic!("an NPC command's target is NPCs: {:?}", spec.target);
            };
            let def = npcs.npc_ids.first().and_then(|&id| defs.npc(id));
            let who = match def {
                None => "NPC",
                Some(d) => or_null(d.name.as_deref()),
            };
            Some(format!("Command {command} on {who}"))
        }
        Action::UseItem(selector) => Some(match selector {
            ItemSelector::BestCutter => "Cut through".to_string(),
            ItemSelector::Fixed(id) => format!("Use the {}", string::to_lower_case(&defs.item_defs().name_of(*id))),
        }),
        Action::ItemCommand(selector) => Some(match selector {
            ItemSelector::Fixed(id) => format!("Rub the {}", string::to_lower_case(&defs.item_defs().name_of(*id))),
            ItemSelector::BestCutter => "Rub".to_string(),
        }),
        Action::Cast(spell_id) => Some(match defs.spell(*spell_id) {
            None => "Cast".to_string(),
            Some(sp) => format!("Cast {}", or_null(sp.name.as_deref())),
        }),
        Action::Bespoke(script) => Some(
            match script {
                BespokeScript::SHANTAY_PASS => "Buy a pass and cross",
                BespokeScript::BANANA_PLANTATION => "Fill the crate and stow away",
                BespokeScript::GREW_ISLAND_ROPE_SWING => "Tie the rope and swing",
                BespokeScript::KEEP_LE_FAYE_SHIP => "Board with a crewmate",
                BespokeScript::VIYELDI_ROPE_DOWN => "Search the beam and go down the rope",
                BespokeScript::SCOT_RUTH_TUNNEL => "Buy Scot Ruth's tunnel and enter it",
                BespokeScript::UNDERGROUND_PASS_OLD_BRIDGE => "Burn the bridge with a lit arrow",
                BespokeScript::UNDERGROUND_PASS_EAST_GRILL => "Tie a rope to the wall grill and climb across",
                BespokeScript::ERNEST_BASEMENT_MAZE => "Pull the levers and cross the maze",
                BespokeScript::PARAMAYA_DORMITORY => "Buy a rest ticket and climb",
                BespokeScript::NIGHTSHADE_PICKUP => "Take a nightshade for the guard",
                BespokeScript::BAXTORIAN_STATUE => "Lay the runes on the stands and use the amulet",
            }
            .to_string(),
        ),
    }
}

fn command_of(target: &Target, command: i32, defs: &ServerData) -> Option<String> {
    let raw: Option<String> = match target {
        Target::Scenery(s) => defs
            .object(s.object_id)
            .and_then(|def| if command == 1 { def.command1.clone() } else { def.command2.clone() }),
        Target::Boundary(b) => defs
            .door_defs()
            .get(b.boundary_id)
            .and_then(|def| if command == 1 { def.command1.clone() } else { def.command2.clone() }),
        Target::Npcs(npcs) => Some(match npcs.npc_ids.first().and_then(|&id| defs.npc(id)) {
            None => "Talk to the ferryman".to_string(),
            Some(def) => format!("Talk to {}", or_null(def.name.as_deref())),
        }),
        Target::SELF => None,
    };
    let raw = raw?;
    if string::is_blank(&raw) {
        return None;
    }
    if string::equals_ignore_case(&raw, "walkto") {
        return Some("Walk through".to_string());
    }
    let replaced = raw.replace('-', " ");
    let words = string::trim(&replaced);
    let mut chars = words.chars();
    let first = chars.next().expect("a word");
    let first = char::from_u32(character::to_upper_case(first as u32)).expect("a char");
    Some(format!("{first}{}", string::to_lower_case(chars.as_str())))
}

fn heading(t: &dyn Transport, action: &str) -> Option<String> {
    let entry = *t.entries().first()?;
    let dest = t.destination_from(entry);
    let from = entry.y / FLOOR_HEIGHT;
    let to = dest.y / FLOOR_HEIGHT;
    if from != to {
        if to == UNDERGROUND {
            return Some("into the underground".to_string());
        }
        if from == UNDERGROUND {
            return Some("to the surface".to_string());
        }
        return if says_vertical(action) { None } else { Some((if to > from { "up" } else { "down" }).to_string()) };
    }
    let dx = dest.x - entry.x;
    let dz = dest.y - entry.y;
    if dx.abs().max(dz.abs()) > COMPASS_RANGE {
        return None;
    }
    if dx == 0 && dz == 0 {
        return None;
    }
    // The world's x grows west and its z south: Al Kharid, east of Lumbridge, has the lower x.
    let mut b = String::new();
    if dz < 0 {
        b.push_str("north");
    } else if dz > 0 {
        b.push_str("south");
    }
    if dx < 0 {
        b.push_str("east");
    } else if dx > 0 {
        b.push_str("west");
    }
    if b.is_empty() { None } else { Some(format!("heading {b}")) }
}

fn says_vertical(action: &str) -> bool {
    let a = string::to_lower_case(action);
    a.contains("up") || a.contains("down")
}
