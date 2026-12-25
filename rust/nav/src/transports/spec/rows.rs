//! `openrsc.nav.transports.spec.Rows`: the vocabulary registry rows are written in, for `use rows::*`: tiles, gates,
//! and the options a row factory takes. Each factory accepts the options its mechanic can honour and panics on any
//! other.
//!
//! Java's `Rows.Option` is [`RowOption`], so as not to hide Rust's `Option`; each of its records is a variant, and
//! [`OptionKind`] stands for the record's class where Java names one (`allowOnly`, `has`).

use std::sync::Arc;

use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::geometry::Point;

use super::by_world::ByWorld;
use super::only_in::OnlyIn;
use super::transport_spec::Spec;
use super::world_gate::WorldGate;
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowOption {
    /// The object stands on the tile, not on the tile it is clicked from.
    ClickAt(Point),
    /// Only for an account the gate admits.
    When(Prereq),
    /// `count` of `item_id`: carrying them is part of the gate, and the crossing spends them.
    Pays(Pays),
    /// The answer to one menu: the option matching any of the keywords. One per menu, in order.
    Answers(Vec<String>),
    /// The object's second command, not its first.
    SecondCommand,
    /// The click starts a conversation that runs before the player is moved; it is not clicked again.
    AwaitsDialog,
    /// The menus repeat the same options, so menu N is answered by the Nth [`RowOption::Answers`].
    Sequenced,
    /// A caveat for route listings that the gate cannot express.
    Note(String),
    /// The crossing is fired by using `item_id` on the object, which spends `spend` of it (0: none). Carrying one
    /// use's worth is part of the gate.
    UsesItem { item_id: i32, spend: i32 },
    /// Only entries inside these inclusive bounds fire this arm, for an object whose landing depends on the side it
    /// is approached from. Several intersect.
    Approach(Approach),
    /// The landscape does not place the object; the handler spawns it, facing this direction.
    Spawned(i32),
    /// A locked door's key: an arm whose gate asks for the item uses it on the door, and keeps it. Any other arm
    /// opens with a click.
    OpenedWith(i32),
    /// Where a door's arm lands, when its handler moves the player beyond the far flank.
    LandsAt { low_to_high: bool, tile: Point },
    /// One arm of a door at `cost` instead of the door's [`RowOption::Costs`], or the door's default without one.
    ArmCost { low_to_high: bool, cost: i32 },
    /// One arm of a door at `price`, its transport's price, instead of 0.
    ArmPrice { low_to_high: bool, price: i32 },
    /// The crossing at this cost, in deci-ticks, instead of its kind's default.
    Costs(i32),
    /// One use can kill a player on this many current Hits or fewer: a failed roll, a fall or a trap at its worst.
    /// Folded into the gate as [`survives`].
    CanKillAt(i32),
}

/// The record class of a [`RowOption`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OptionKind {
    ClickAt,
    When,
    Pays,
    Answers,
    SecondCommand,
    AwaitsDialog,
    Sequenced,
    Note,
    UsesItem,
    Approach,
    Spawned,
    OpenedWith,
    LandsAt,
    ArmCost,
    ArmPrice,
    Costs,
    CanKillAt,
}

impl RowOption {
    pub fn kind(&self) -> OptionKind {
        match self {
            RowOption::ClickAt(_) => OptionKind::ClickAt,
            RowOption::When(_) => OptionKind::When,
            RowOption::Pays(_) => OptionKind::Pays,
            RowOption::Answers(_) => OptionKind::Answers,
            RowOption::SecondCommand => OptionKind::SecondCommand,
            RowOption::AwaitsDialog => OptionKind::AwaitsDialog,
            RowOption::Sequenced => OptionKind::Sequenced,
            RowOption::Note(_) => OptionKind::Note,
            RowOption::UsesItem { .. } => OptionKind::UsesItem,
            RowOption::Approach(_) => OptionKind::Approach,
            RowOption::Spawned(_) => OptionKind::Spawned,
            RowOption::OpenedWith(_) => OptionKind::OpenedWith,
            RowOption::LandsAt { .. } => OptionKind::LandsAt,
            RowOption::ArmCost { .. } => OptionKind::ArmCost,
            RowOption::ArmPrice { .. } => OptionKind::ArmPrice,
            RowOption::Costs(_) => OptionKind::Costs,
            RowOption::CanKillAt(_) => OptionKind::CanKillAt,
        }
    }
}

/// `count` of `item_id`: carrying them is part of the gate, and the crossing spends them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pays {
    pub item_id: i32,
    pub count: i32,
}

/// Only entries inside these inclusive bounds fire this arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Approach {
    pub x_min: i32,
    pub x_max: i32,
    pub y_min: i32,
    pub y_max: i32,
}

/// Where the player stands to fire the crossing.
pub fn from(x: i32, z: i32) -> Point {
    Point::of(x, z)
}

/// Where the server puts the player.
pub fn to(x: i32, z: i32) -> Point {
    Point::of(x, z)
}

pub fn tiles(tiles: &[Point]) -> Vec<Point> {
    tiles.to_vec()
}

/// A handler's test of the player's own coordinate against an absolute bound, as in `player.getX() <= 425`, which is
/// `player_x_at_most(425)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerSide {
    pub on_x: bool,
    pub bound: i32,
    pub at_most: bool,
}

impl PlayerSide {
    /// Whether the test holds for a player on `tile`.
    pub fn holds(&self, tile: Point) -> bool {
        let v = if self.on_x { tile.x } else { tile.y };
        if self.at_most { v <= self.bound } else { v >= self.bound }
    }
}

pub fn player_x_at_most(x: i32) -> PlayerSide {
    PlayerSide { on_x: true, bound: x, at_most: true }
}

pub fn player_x_at_least(x: i32) -> PlayerSide {
    PlayerSide { on_x: true, bound: x, at_most: false }
}

pub fn player_y_at_most(z: i32) -> PlayerSide {
    PlayerSide { on_x: false, bound: z, at_most: true }
}

pub fn player_y_at_least(z: i32) -> PlayerSide {
    PlayerSide { on_x: false, bound: z, at_most: false }
}

/// One arm per tile of `from`, made by `arm` with whether `side` holds there, for a handler that picks the landing by
/// the player's tile. `arm` gives none where the handler moves nobody from the tile; those are left out.
pub fn by_side(side: PlayerSide, arm: impl Fn(Point, bool) -> Option<Spec>, from: &[Point]) -> Vec<Spec> {
    from.iter().filter_map(|&f| arm(f, side.holds(f))).collect()
}

pub fn click_at(x: i32, z: i32) -> RowOption {
    RowOption::ClickAt(Point::of(x, z))
}

pub fn click_at_tile(tile: Point) -> RowOption {
    RowOption::ClickAt(tile)
}

pub fn when(gate: Prereq) -> RowOption {
    RowOption::When(gate)
}

pub fn pays(item_id: i32, count: i32) -> RowOption {
    RowOption::Pays(Pays { item_id, count })
}

pub fn answers(keywords: &[&str]) -> RowOption {
    RowOption::Answers(keywords.iter().map(|k| k.to_string()).collect())
}

pub fn second_command() -> RowOption {
    RowOption::SecondCommand
}

pub fn awaits_dialog() -> RowOption {
    RowOption::AwaitsDialog
}

pub fn sequenced() -> RowOption {
    RowOption::Sequenced
}

pub fn note(text: &str) -> RowOption {
    RowOption::Note(text.to_string())
}

pub fn opened_with(item_id: i32) -> RowOption {
    RowOption::OpenedWith(item_id)
}

pub fn low_to_high_lands_at(x: i32, z: i32) -> RowOption {
    RowOption::LandsAt { low_to_high: true, tile: Point::of(x, z) }
}

pub fn high_to_low_lands_at(x: i32, z: i32) -> RowOption {
    RowOption::LandsAt { low_to_high: false, tile: Point::of(x, z) }
}

pub fn low_to_high_cost(cost: i32) -> RowOption {
    RowOption::ArmCost { low_to_high: true, cost }
}

pub fn high_to_low_cost(cost: i32) -> RowOption {
    RowOption::ArmCost { low_to_high: false, cost }
}

pub fn high_to_low_price(price: i32) -> RowOption {
    RowOption::ArmPrice { low_to_high: false, price }
}

pub fn costs(cost: i32) -> RowOption {
    RowOption::Costs(cost)
}

pub fn can_kill_at(hits: i32) -> RowOption {
    RowOption::CanKillAt(hits)
}

/// Current Hits above `hits`.
pub fn survives(hits: i32) -> Prereq {
    level(Skill::HITS, hits + 1)
}

pub fn only_in(world: WorldGate, spec: Spec) -> Spec {
    Arc::new(OnlyIn { world, spec })
}

/// One constant declared `admitted` on the worlds `world` admits, `otherwise` elsewhere.
pub fn by_world(world: WorldGate, admitted: Spec, otherwise: Spec) -> Spec {
    Arc::new(ByWorld::new(world, admitted, otherwise))
}

pub fn uses_item(item_id: i32, spend: i32) -> RowOption {
    RowOption::UsesItem { item_id, spend }
}

pub fn spawned(direction: i32) -> RowOption {
    RowOption::Spawned(direction)
}

/// This arm fires from `(x, z)` only.
pub fn only_from(x: i32, z: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: x, x_max: x, y_min: z, y_max: z })
}

pub fn x_at_least(x: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: x, x_max: i32::MAX, y_min: i32::MIN, y_max: i32::MAX })
}

pub fn x_at_most(x: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: i32::MIN, x_max: x, y_min: i32::MIN, y_max: i32::MAX })
}

pub fn x_in(min: i32, max: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: min, x_max: max, y_min: i32::MIN, y_max: i32::MAX })
}

pub fn z_at_least(z: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: i32::MIN, x_max: i32::MAX, y_min: z, y_max: i32::MAX })
}

pub fn z_at_most(z: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: i32::MIN, x_max: i32::MAX, y_min: i32::MIN, y_max: z })
}

pub fn z_in(min: i32, max: i32) -> RowOption {
    RowOption::Approach(Approach { x_min: i32::MIN, x_max: i32::MAX, y_min: min, y_max: max })
}

pub fn quest_complete(quest: QuestId) -> Prereq {
    Prereq::fact(Fact::quest_complete(quest.id()))
}

/// At `stage` or later; a completed quest counts.
pub fn quest_at_least(quest: QuestId, stage: i32) -> Prereq {
    Prereq::fact(Fact::quest_at_least(quest.id(), stage))
}

pub fn quest_at(quest: QuestId, stage: i32) -> Prereq {
    Prereq::fact(Fact::quest_equals(quest.id(), stage))
}

pub fn not_quest_at(quest: QuestId, stage: i32) -> Prereq {
    Prereq::not_fact(Fact::quest_equals(quest.id(), stage))
}

pub fn not_quest_complete(quest: QuestId) -> Prereq {
    Prereq::not_fact(Fact::quest_complete(quest.id()))
}

pub fn not_quest_at_least(quest: QuestId, stage: i32) -> Prereq {
    Prereq::not_fact(Fact::quest_at_least(quest.id(), stage))
}

pub fn cache(key: &str) -> Prereq {
    Prereq::fact(Fact::cache_bool(key, true))
}

pub fn cache_at_least(key: &str, min: i32) -> Prereq {
    Prereq::fact(Fact::cache_int_at_least(key, min))
}

/// At least `level` in the current level, not the base level, as the server's skill checks read it.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L65>.
pub fn level(skill: Skill, level: i32) -> Prereq {
    Prereq::fact(Fact::skill_at_least(skill, level))
}

pub fn carrying(item_id: i32, count: i32) -> Prereq {
    Prereq::fact(Fact::carried_at_least(item_id, count))
}

pub fn wearing(item_id: i32) -> Prereq {
    Prereq::fact(Fact::wearing(item_id))
}

pub(crate) fn gate_of(options: &[RowOption]) -> Prereq {
    let mut gates = Vec::new();
    for o in options {
        match o {
            RowOption::When(gate) => gates.push(gate.clone()),
            RowOption::Pays(p) => gates.push(Prereq::fact(Fact::carried_at_least(p.item_id, p.count))),
            RowOption::CanKillAt(hits) => gates.push(survives(*hits)),
            _ => {}
        }
    }
    match gates.len() {
        0 => Prereq::always(),
        1 => gates.remove(0),
        _ => Prereq::all(&gates),
    }
}

pub(crate) fn approach_of(options: &[RowOption]) -> Approach {
    let mut out = Approach { x_min: i32::MIN, x_max: i32::MAX, y_min: i32::MIN, y_max: i32::MAX };
    for o in options {
        if let RowOption::Approach(a) = o {
            out.x_min = out.x_min.max(a.x_min);
            out.x_max = out.x_max.min(a.x_max);
            out.y_min = out.y_min.max(a.y_min);
            out.y_max = out.y_max.min(a.y_max);
        }
    }
    out
}

/// The first option of `kind`.
pub(crate) fn find(kind: OptionKind, options: &[RowOption]) -> Option<&RowOption> {
    options.iter().find(|o| o.kind() == kind)
}

pub(crate) fn pays_of(options: &[RowOption]) -> Option<Pays> {
    options.iter().find_map(|o| if let RowOption::Pays(p) = o { Some(*p) } else { None })
}

pub(crate) fn all_pays_of(options: &[RowOption]) -> Vec<Pays> {
    options.iter().filter_map(|o| if let RowOption::Pays(p) = o { Some(*p) } else { None }).collect()
}

pub(crate) fn click_at_of(options: &[RowOption]) -> Option<Point> {
    options.iter().find_map(|o| if let RowOption::ClickAt(t) = o { Some(*t) } else { None })
}

pub(crate) fn note_of(options: &[RowOption]) -> Option<String> {
    options.iter().find_map(|o| if let RowOption::Note(t) = o { Some(t.clone()) } else { None })
}

pub(crate) fn answers_of(options: &[RowOption]) -> Vec<Vec<String>> {
    options.iter().filter_map(|o| if let RowOption::Answers(k) = o { Some(k.clone()) } else { None }).collect()
}

pub(crate) fn has(kind: OptionKind, options: &[RowOption]) -> bool {
    options.iter().any(|o| o.kind() == kind)
}

pub(crate) fn allow_only(mechanic: &str, options: &[RowOption], allowed: &[OptionKind]) {
    for o in options {
        if !allowed.contains(&o.kind()) {
            panic!("{mechanic} cannot honour {o:?}");
        }
    }
}
