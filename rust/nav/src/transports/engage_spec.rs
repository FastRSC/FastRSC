//! `openrsc.nav.transports.EngageSpec`.

use fastrsc_account_data::container::{Inventory, InventorySlot};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

/// How a transport is fired, as data: an action on a target, then the menus to answer. It carries no walking and no
/// execution code; whoever drives the route interprets it.
///
/// - `dialog`: keyword groups for the menus the engagement opens; empty when it opens none.
/// - `awaits_dialog`: whether the engagement starts a conversation that must run to its end before the player moves,
///   so the target is not clicked again meanwhile; true whenever `dialog` is non-empty.
/// - `stand`: where the player must be before the action is sent.
/// - `sequenced_dialog`: whether menu N is answered by group N, by position, rather than by whichever group matches
///   its options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngageSpec {
    pub action: Action,
    pub target: Target,
    pub dialog: Vec<Vec<String>>,
    pub awaits_dialog: bool,
    pub stand: Stand,
    pub sequenced_dialog: bool,
}

/// Where the player must be before the action is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stand {
    /// On the transport's entry tile exactly: the landing, or whether the click works, depends on it.
    ON_ENTRY,
    /// On any tile from which the server accepts the click on the target.
    IN_REACH,
    /// Anywhere the target is in view.
    IN_VIEW,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The object's first or second option, 1 or 2.
    Interact(i32),
    /// The NPC's first or second command option, 1 or 2, rather than talking to it.
    NpcCommand(i32),
    UseItem(ItemSelector),
    /// The inventory item's own command, such as rubbing an amulet; its target is [`Target::SELF`].
    ItemCommand(ItemSelector),
    /// The spell cast on [`Target::SELF`], or at a [`Target::Scenery`].
    Cast(i32),
    /// A crossing that takes more than one engagement, driven by the hand-written script it names. An interpreter
    /// that has no such script cannot take the hop.
    Bespoke(BespokeScript),
}

impl Action {
    pub const INTERACT_1: Action = Action::Interact(1);
    pub const INTERACT_2: Action = Action::Interact(2);

    pub fn interact(command: i32) -> Action {
        if command != 1 && command != 2 {
            panic!("command must be 1 or 2, got {command}");
        }
        Action::Interact(command)
    }

    pub fn npc_command(command: i32) -> Action {
        if command != 1 && command != 2 {
            panic!("command must be 1 or 2, got {command}");
        }
        Action::NpcCommand(command)
    }

    pub fn use_item(item_id: i32) -> Action {
        Action::UseItem(ItemSelector::Fixed(item_id))
    }

    pub fn item_command(item_id: i32) -> Action {
        Action::ItemCommand(ItemSelector::Fixed(item_id))
    }
}

/// The crossings an interpreter must script by hand, one per [`Action::Bespoke`] transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BespokeScript {
    SHANTAY_PASS,
    BANANA_PLANTATION,
    GREW_ISLAND_ROPE_SWING,
    KEEP_LE_FAYE_SHIP,
    VIYELDI_ROPE_DOWN,
    SCOT_RUTH_TUNNEL,
    UNDERGROUND_PASS_OLD_BRIDGE,
    UNDERGROUND_PASS_EAST_GRILL,
    ERNEST_BASEMENT_MAZE,
    PARAMAYA_DORMITORY,
    NIGHTSHADE_PICKUP,
    BAXTORIAN_STATUE,
}

/// Which inventory item an item action uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemSelector {
    Fixed(i32),
    /// A knife if one is carried, else the first carried melee weapon.
    BestCutter,
}

impl ItemSelector {
    /// The slot of `pack` this selects, or none when no item qualifies.
    pub fn pick_from<'p>(&self, pack: &'p dyn Inventory, defs: &ServerData) -> Option<&'p InventorySlot> {
        match *self {
            ItemSelector::Fixed(item_id) => pack.slots().iter().find(|it| it.item == item_id),
            ItemSelector::BestCutter => {
                let mut weapon = None;
                for it in pack.slots() {
                    if it.item == item_id::KNIFE {
                        return Some(it);
                    }
                    if weapon.is_none() && defs.item(it.item).is_some_and(|def| def.is_melee_weapon()) {
                        weapon = Some(it);
                    }
                }
                weapon
            }
        }
    }
}

/// A scenery object anchored on `(x, y)`. `also_ids` are other objects that may stand on that tile instead and answer
/// the same click, such as the stump of a cut jungle tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Scenery {
    pub object_id: i32,
    pub x: i32,
    pub y: i32,
    pub also_ids: Vec<i32>,
}

impl Scenery {
    pub fn new(object_id: i32, x: i32, y: i32) -> Scenery {
        Scenery { object_id, x, y, also_ids: Vec::new() }
    }

    pub fn matches(&self, id: i32) -> bool {
        id == self.object_id || self.also_ids.contains(&id)
    }
}

/// A wall object on `(x, y)` facing `dir`; a negative `dir` matches any.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Boundary {
    pub boundary_id: i32,
    pub x: i32,
    pub y: i32,
    pub dir: i32,
}

/// The NPCs of these spawns, by server index; the nearest one that can be engaged is used. `npc_ids` are the ids
/// those spawns have.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Npcs {
    pub server_indexes: Vec<i32>,
    pub npc_ids: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Scenery(Scenery),
    Boundary(Boundary),
    Npcs(Npcs),
    /// No world target: the action is on the player or their inventory, fired from anywhere.
    SELF,
}

impl Target {
    pub fn default_stand(&self) -> Stand {
        match self {
            Target::Scenery(_) => Stand::ON_ENTRY,
            Target::Boundary(_) => Stand::IN_REACH,
            Target::Npcs(_) | Target::SELF => Stand::IN_VIEW,
        }
    }
}

fn java_list(ids: &[i32]) -> String {
    let parts: Vec<String> = ids.iter().map(i32::to_string).collect();
    format!("[{}]", parts.join(", "))
}

impl EngageSpec {
    /// The canonical constructor: a none `stand` takes the target's [`Target::default_stand`].
    pub fn new(
        action: Action,
        target: Target,
        dialog: Vec<Vec<String>>,
        awaits_dialog: bool,
        stand: Option<Stand>,
        sequenced_dialog: bool,
    ) -> EngageSpec {
        let stand = stand.unwrap_or_else(|| target.default_stand());
        EngageSpec { action, target, dialog, awaits_dialog, stand, sequenced_dialog }
    }

    pub fn of(action: Action, target: Target) -> EngageSpec {
        EngageSpec::new(action, target, Vec::new(), false, None, false)
    }

    /// `action` on `target`, then each menu answered by the first group that matches it.
    pub fn of_dialog(action: Action, target: Target, dialog: Vec<Vec<String>>) -> EngageSpec {
        EngageSpec::new(action, target, dialog, true, None, false)
    }

    /// `action` on `target`, then menu N answered by group N, for menus whose options repeat.
    pub fn sequence(action: Action, target: Target, dialog: Vec<Vec<String>>) -> EngageSpec {
        EngageSpec::new(action, target, dialog, true, None, true)
    }

    pub fn bespoke(script: BespokeScript) -> EngageSpec {
        EngageSpec::new(Action::Bespoke(script), Target::SELF, Vec::new(), false, Some(Stand::ON_ENTRY), false)
    }

    /// A one-line description for route listings, naming objects and items by id.
    pub fn describe(&self) -> String {
        let verb = match &self.action {
            Action::Interact(c) => (if *c == 2 { "interact(2) with" } else { "interact with" }).to_string(),
            Action::NpcCommand(c) => format!("command({c}) on"),
            Action::UseItem(s) => format!("use {} on", describe_selector(s)),
            Action::ItemCommand(s) => format!("command (rub) {} \u{2014}", describe_selector(s)),
            Action::Cast(id) => format!("cast spell {id} at"),
            Action::Bespoke(script) => format!("run bespoke script {script:?} for"),
        };
        let what = match &self.target {
            Target::Scenery(s) => format!(
                "scenery {}{} @({},{})",
                s.object_id,
                if s.also_ids.is_empty() { String::new() } else { format!(" (or {})", java_list(&s.also_ids)) },
                s.x,
                s.y
            ),
            Target::Boundary(b) => format!("boundary {} @({},{})", b.boundary_id, b.x, b.y),
            Target::Npcs(n) => format!("npc {}", java_list(&n.npc_ids)),
            Target::SELF => "self".to_string(),
        };
        let menus =
            if self.dialog.is_empty() { String::new() } else { format!(" and answer {} menus", self.dialog.len()) };
        format!("{verb} {what}{menus}")
    }
}

fn describe_selector(s: &ItemSelector) -> String {
    match s {
        ItemSelector::Fixed(id) => format!("item {id}"),
        ItemSelector::BestCutter => "best cutter".to_string(),
    }
}
