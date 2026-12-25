//! `openrsc.nav.eligibility.EligibilityInputs` and its `Fact`.

use std::fmt;

use fastrsc_account_data::container::{Inventory, NoteForm};
use fastrsc_account_data::quest::{QuestId, QuestPoints};
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::defs::ItemDefs;
use fastrsc_game_data::server_data::ServerData;

use super::route_context::RouteContext;
use super::{entrana_access, glarial_tomb_access, mage_arena_access, meals, melee_weapons};

/// One threshold comparison on an account. What `item_id`, `skill`, `threshold` and `cache_key` hold depends on the
/// [`Kind`]; a field the kind does not use is `-1`, `0` or none. Quest facts keep the server's quest id in `item_id`.
/// Item counts are of unnoted items, worn ones included, except [`Kind::OWNED_AT_LEAST`]'s.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Fact {
    pub kind: Kind,
    pub item_id: i32,
    pub skill: Option<Skill>,
    pub threshold: i32,
    pub cache_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// At least `threshold` of `item_id` carried.
    CARRIED_AT_LEAST,
    /// `item_id` carried, worn or not: a carried item can be put on before the gate.
    WEARING,
    /// The current level of `skill` at least `threshold`. For Hits the base level also passes while a
    /// [`meals`] meal is carried, since it can be eaten back first.
    SKILL_AT_LEAST,
    /// The base level of `skill`, which no drain lowers, at least `threshold`.
    BASE_SKILL_AT_LEAST,
    /// Quest `item_id` at stage `threshold` or later, or complete (stage -1).
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/constants/Quests.java#L58>.
    QUEST_AT_LEAST,
    /// Quest `item_id` complete.
    QUEST_COMPLETE,
    /// Quest `item_id` at exactly stage `threshold`; completion does not count.
    QUEST_EQUALS,
    /// Any item [`melee_weapons`] counts carried.
    CARRYING_MELEE_WEAPON,
    /// At most `threshold` of `item_id` carried; 0 means none.
    NOT_CARRYING,
    /// Room in the pack for `threshold` more of `item_id`.
    ROOM_FOR,
    /// Nothing carried that [`entrana_access`] blocks.
    NOT_CARRYING_COMBAT_GEAR,
    /// Nothing carried that [`glarial_tomb_access`] refuses.
    NOT_CARRYING_TOMB_BANNED,
    /// Nothing carried that [`mage_arena_access`] refuses.
    NOT_CARRYING_MAGE_ARENA_BANNED,
    /// The server player-cache boolean `cache_key` on (`threshold` 1) or off (0). The account answers from the values
    /// it tracks; a key it does not track passes.
    CACHE_BOOL,
    /// The server player-cache int `cache_key` at least `threshold`. A key the account does not track passes.
    CACHE_INT_AT_LEAST,
    /// The server player-cache int `cache_key` exactly `threshold`. A key the account does not track passes.
    CACHE_INT_EQUALS,
    /// Quest points, summed over the account's completed quests, at least `threshold`.
    QUEST_POINTS_AT_LEAST,
    /// The sum of every base level at least `threshold`.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Skills.java#L88>.
    TOTAL_LEVEL_AT_LEAST,
    /// `NavPolicy.teleport_spells` set: the caller's policy, not account state.
    TELEPORT_SPELLS_ALLOWED,
    /// `NavPolicy.teleport_jewellery` set: the caller's policy, not account state.
    TELEPORT_JEWELLERY_ALLOWED,
    /// At least `threshold` of `item_id` owned: carried or banked, noted or not, as the account's holdings count
    /// both forms. Not for a transport's gate, which the route planner models from what is carried and refuses this
    /// in; a fare's condition may read it, for what a bank stop could draw.
    OWNED_AT_LEAST,
    /// The account tagged with the group `cache_key` names, as the account's groups list. Not for a transport's gate,
    /// which the route planner refuses this in.
    IN_GROUP,
}

const CACHE_READ_BY_PRESENCE: [&str; 2] = ["stalagmite", "shantay_jail"];

impl Fact {
    fn new(kind: Kind, item_id: i32, skill: Option<Skill>, threshold: i32, cache_key: Option<&str>) -> Fact {
        Fact { kind, item_id, skill, threshold, cache_key: cache_key.map(str::to_string) }
    }

    pub fn carried_at_least(item_id: i32, count: i32) -> Fact {
        Fact::new(Kind::CARRIED_AT_LEAST, item_id, None, count, None)
    }

    pub fn not_carrying(item_id: i32) -> Fact {
        Fact::new(Kind::NOT_CARRYING, item_id, None, 0, None)
    }

    pub fn not_carrying_at_most(item_id: i32, at_most: i32) -> Fact {
        Fact::new(Kind::NOT_CARRYING, item_id, None, at_most, None)
    }

    pub fn room_for(item_id: i32, count: i32) -> Fact {
        Fact::new(Kind::ROOM_FOR, item_id, None, count, None)
    }

    pub fn wearing(item_id: i32) -> Fact {
        Fact::new(Kind::WEARING, item_id, None, 1, None)
    }

    pub fn skill_at_least(skill: Skill, level: i32) -> Fact {
        Fact::new(Kind::SKILL_AT_LEAST, -1, Some(skill), level, None)
    }

    pub fn base_skill_at_least(skill: Skill, level: i32) -> Fact {
        Fact::new(Kind::BASE_SKILL_AT_LEAST, -1, Some(skill), level, None)
    }

    pub fn quest_at_least(quest_id: i32, stage: i32) -> Fact {
        Fact::new(Kind::QUEST_AT_LEAST, quest_id, None, stage, None)
    }

    pub fn quest_complete(quest_id: i32) -> Fact {
        Fact::new(Kind::QUEST_COMPLETE, quest_id, None, -1, None)
    }

    pub fn quest_equals(quest_id: i32, stage: i32) -> Fact {
        Fact::new(Kind::QUEST_EQUALS, quest_id, None, stage, None)
    }

    pub fn carrying_melee_weapon() -> Fact {
        Fact::new(Kind::CARRYING_MELEE_WEAPON, -1, None, 0, None)
    }

    pub fn not_carrying_combat_gear() -> Fact {
        Fact::new(Kind::NOT_CARRYING_COMBAT_GEAR, -1, None, 0, None)
    }

    pub fn not_carrying_tomb_banned() -> Fact {
        Fact::new(Kind::NOT_CARRYING_TOMB_BANNED, -1, None, 0, None)
    }

    pub fn not_carrying_mage_arena_banned() -> Fact {
        Fact::new(Kind::NOT_CARRYING_MAGE_ARENA_BANNED, -1, None, 0, None)
    }

    pub fn cache_bool(key: &str, target: bool) -> Fact {
        Fact::new(Kind::CACHE_BOOL, -1, None, if target { 1 } else { 0 }, Some(key))
    }

    /// Whether the server tests cache boolean `key` by its presence alone, so that a stored `false` reads as on and
    /// off means the key is absent. Every other key is read by value.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java#L119>
    /// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/ShantayPassNpcs.java#L235>.
    pub fn cache_read_by_presence(key: &str) -> bool {
        CACHE_READ_BY_PRESENCE.contains(&key)
    }

    pub fn cache_int_at_least(key: &str, min: i32) -> Fact {
        Fact::new(Kind::CACHE_INT_AT_LEAST, -1, None, min, Some(key))
    }

    pub fn cache_int_equals(key: &str, value: i32) -> Fact {
        Fact::new(Kind::CACHE_INT_EQUALS, -1, None, value, Some(key))
    }

    pub fn quest_points_at_least(min: i32) -> Fact {
        Fact::new(Kind::QUEST_POINTS_AT_LEAST, -1, None, min, None)
    }

    pub fn total_level_at_least(min: i32) -> Fact {
        Fact::new(Kind::TOTAL_LEVEL_AT_LEAST, -1, None, min, None)
    }

    pub fn teleport_spells_allowed() -> Fact {
        Fact::new(Kind::TELEPORT_SPELLS_ALLOWED, -1, None, 1, None)
    }

    pub fn teleport_jewellery_allowed() -> Fact {
        Fact::new(Kind::TELEPORT_JEWELLERY_ALLOWED, -1, None, 1, None)
    }

    pub fn owned_at_least(item_id: i32, count: i32) -> Fact {
        Fact::new(Kind::OWNED_AT_LEAST, item_id, None, count, None)
    }

    pub fn in_group(group: &str) -> Fact {
        Fact::new(Kind::IN_GROUP, -1, None, 0, Some(group))
    }

    fn skill(&self) -> Skill {
        self.skill.expect("a skill fact has its skill")
    }

    fn key(&self) -> &str {
        self.cache_key.as_deref().unwrap_or("null")
    }

    /// The fact in words, naming items by their `ItemId` constant and quests by name.
    pub fn describe(&self) -> String {
        self.display(None)
    }

    /// [`Fact::describe`] with items named as `defs`' world names them; as it does when none.
    pub fn display(&self, defs: Option<&ItemDefs>) -> String {
        let t = self.threshold;
        match self.kind {
            Kind::CARRIED_AT_LEAST => format!("carrying \u{2265}{t} {}", item_name(defs, self.item_id)),
            Kind::NOT_CARRYING => format!("carrying \u{2264}{t} {}", item_name(defs, self.item_id)),
            Kind::ROOM_FOR => format!("room for {t} {}", item_name(defs, self.item_id)),
            Kind::WEARING => format!("wearing {}", item_name(defs, self.item_id)),
            Kind::SKILL_AT_LEAST => format!("{} \u{2265} {t}", self.skill().name().to_lowercase()),
            Kind::BASE_SKILL_AT_LEAST => format!("base {} \u{2265} {t}", self.skill().name().to_lowercase()),
            Kind::QUEST_AT_LEAST => format!("{} at stage \u{2265} {t} or done", QuestId::name_of(self.item_id)),
            Kind::QUEST_COMPLETE => format!("{} complete", QuestId::name_of(self.item_id)),
            Kind::QUEST_EQUALS => format!("{} at stage {t} exactly", QuestId::name_of(self.item_id)),
            Kind::CARRYING_MELEE_WEAPON => "carrying a melee weapon".to_string(),
            Kind::NOT_CARRYING_COMBAT_GEAR => "no Entrana-blocked gear".to_string(),
            Kind::NOT_CARRYING_TOMB_BANNED => "no tomb-banned gear".to_string(),
            Kind::NOT_CARRYING_MAGE_ARENA_BANNED => "no gear the Mage Arena barrier refuses".to_string(),
            Kind::CACHE_BOOL => format!("cache {}={}", self.key(), if self.cache_target() { "on" } else { "off" }),
            Kind::CACHE_INT_AT_LEAST => format!("cache {} \u{2265} {t}", self.key()),
            Kind::CACHE_INT_EQUALS => format!("cache {} = {t}", self.key()),
            Kind::QUEST_POINTS_AT_LEAST => format!("quest points \u{2265} {t}"),
            Kind::TOTAL_LEVEL_AT_LEAST => format!("total level \u{2265} {t}"),
            Kind::TELEPORT_SPELLS_ALLOWED => "teleport spells allowed".to_string(),
            Kind::TELEPORT_JEWELLERY_ALLOWED => "teleport jewellery allowed".to_string(),
            Kind::OWNED_AT_LEAST => format!("owning \u{2265}{t} {}", item_name(defs, self.item_id)),
            Kind::IN_GROUP => format!("in group {}", self.key()),
        }
    }

    /// For a [`Kind::CACHE_BOOL`] fact, the value the key must hold.
    pub fn cache_target(&self) -> bool {
        self.threshold != 0
    }

    /// Whether the fact holds for the account in `ctx`.
    pub fn test(&self, ctx: &RouteContext<'_>) -> bool {
        let state = ctx.account;
        let policy = ctx.policy;
        let t = self.threshold;
        match self.kind {
            Kind::CARRIED_AT_LEAST => state.inventory().count(self.item_id) >= i64::from(t),
            Kind::NOT_CARRYING => state.inventory().count(self.item_id) <= i64::from(t),
            Kind::ROOM_FOR => state.inventory().has_space_for(ctx.server_data, self.item_id, i64::from(t)),
            Kind::WEARING => state.inventory().count(self.item_id) >= 1,
            Kind::SKILL_AT_LEAST => {
                state.stats().level(self.skill()) >= t
                    || (self.food_lifts()
                        && state.stats().base_level(self.skill()) >= t
                        && meals::carried(state.inventory()))
            }
            Kind::BASE_SKILL_AT_LEAST => state.stats().base_level(self.skill()) >= t,
            Kind::QUEST_AT_LEAST => {
                let stage = state.quests().stage(self.item_id);
                stage < 0 || stage >= t
            }
            Kind::QUEST_COMPLETE => state.quests().stage(self.item_id) < 0,
            Kind::QUEST_EQUALS => state.quests().stage(self.item_id) == t,
            Kind::CARRYING_MELEE_WEAPON => melee_weapons::carried(state.inventory(), ctx.server_data),
            Kind::NOT_CARRYING_COMBAT_GEAR => !entrana_access::carries_blocked_gear(state, ctx.server_data),
            Kind::NOT_CARRYING_TOMB_BANNED => !glarial_tomb_access::carries_banned_gear(state, ctx.server_data),
            Kind::NOT_CARRYING_MAGE_ARENA_BANNED => !mage_arena_access::carries_refused_gear(state, ctx.server_data),
            Kind::CACHE_BOOL => state.cache_values().bool(self.key(), self.cache_target()) == self.cache_target(),
            Kind::CACHE_INT_AT_LEAST => state.cache_values().int_value(self.key(), t) >= t,
            Kind::CACHE_INT_EQUALS => state.cache_values().int_value(self.key(), t) == t,
            Kind::QUEST_POINTS_AT_LEAST => state.quests().quest_points() >= t,
            Kind::TOTAL_LEVEL_AT_LEAST => state.stats().total_level() >= t,
            Kind::TELEPORT_SPELLS_ALLOWED => policy.teleport_spells,
            Kind::TELEPORT_JEWELLERY_ALLOWED => policy.teleport_jewellery,
            Kind::OWNED_AT_LEAST => state.owned().count_form(NoteForm::BOTH, self.item_id) >= i64::from(t),
            Kind::IN_GROUP => state.groups().iter().any(|g| g == self.key()),
        }
    }

    /// Whether [`Fact::test_banked`] can answer differently from [`Fact::test`] for this fact.
    pub fn bank_relaxed(&self) -> bool {
        self.kind == Kind::CARRIED_AT_LEAST
            || self.kind == Kind::ROOM_FOR
            || self.kind == Kind::WEARING
            || self.kind == Kind::CARRYING_MELEE_WEAPON
            || self.bans_items()
            || self.food_lifts()
    }

    /// Whether this fact refuses carried items, which a stop can bank.
    pub fn bans_items(&self) -> bool {
        self.kind == Kind::NOT_CARRYING
            || self.kind == Kind::NOT_CARRYING_COMBAT_GEAR
            || self.kind == Kind::NOT_CARRYING_TOMB_BANNED
            || self.kind == Kind::NOT_CARRYING_MAGE_ARENA_BANNED
    }

    /// For a fact that refuses carried items, each one `pack` holds more of than it allows, with the most it allows,
    /// counted as the item: [`Kind::NOT_CARRYING`]'s threshold, what the tomb lets in worn off the pack, else 0. Empty
    /// where the fact holds or refuses nothing. Banking down to those counts, and the notes too where
    /// [`Fact::refuses_notes`], makes it hold. In the order the items are first refused.
    pub fn refused(&self, pack: &dyn Inventory, sd: &ServerData) -> Vec<(i32, i64)> {
        let mut out: Vec<(i32, i64)> = Vec::new();
        match self.kind {
            Kind::NOT_CARRYING => {
                if pack.count(self.item_id) > i64::from(self.threshold) {
                    out.push((self.item_id, i64::from(self.threshold)));
                }
            }
            Kind::NOT_CARRYING_COMBAT_GEAR | Kind::NOT_CARRYING_TOMB_BANNED | Kind::NOT_CARRYING_MAGE_ARENA_BANNED => {
                for it in pack.slots() {
                    let refuses = match self.kind {
                        Kind::NOT_CARRYING_COMBAT_GEAR => entrana_access::blocked(it.item, sd),
                        Kind::NOT_CARRYING_TOMB_BANNED => {
                            pack.takes_pack_slot(it) && glarial_tomb_access::is_banned(sd, it.item)
                        }
                        _ => mage_arena_access::refused(it.item, sd),
                    };
                    if refuses {
                        match out.iter_mut().find(|(id, _)| *id == it.item) {
                            Some(e) => e.1 = 0,
                            None => out.push((it.item, 0)),
                        }
                    }
                }
                if self.kind == Kind::NOT_CARRYING_TOMB_BANNED {
                    for it in pack.slots() {
                        if !pack.takes_pack_slot(it)
                            && let Some(e) = out.iter_mut().find(|(id, _)| *id == it.item)
                        {
                            e.1 += i64::from(it.amount);
                        }
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Whether this fact refuses an item's notes as well as the item: the gear checks read every slot.
    pub fn refuses_notes(&self) -> bool {
        self.bans_items() && self.kind != Kind::NOT_CARRYING
    }

    /// Whether this is a current-level Hits gate, which carried food lets the base level pass.
    pub fn food_lifts(&self) -> bool {
        self.kind == Kind::SKILL_AT_LEAST && self.skill == Some(Skill::HITS)
    }

    /// Whether [`Fact::test`] reads the carried items. Two views of one account that differ only in what they carry
    /// can answer differently only for these facts.
    pub fn reads_pack(&self) -> bool {
        match self.kind {
            Kind::CARRIED_AT_LEAST
            | Kind::NOT_CARRYING
            | Kind::ROOM_FOR
            | Kind::WEARING
            | Kind::CARRYING_MELEE_WEAPON
            | Kind::NOT_CARRYING_COMBAT_GEAR
            | Kind::NOT_CARRYING_TOMB_BANNED
            | Kind::NOT_CARRYING_MAGE_ARENA_BANNED
            | Kind::OWNED_AT_LEAST => true,
            Kind::SKILL_AT_LEAST => self.food_lifts(),
            Kind::BASE_SKILL_AT_LEAST
            | Kind::QUEST_AT_LEAST
            | Kind::QUEST_COMPLETE
            | Kind::QUEST_EQUALS
            | Kind::CACHE_BOOL
            | Kind::CACHE_INT_AT_LEAST
            | Kind::CACHE_INT_EQUALS
            | Kind::QUEST_POINTS_AT_LEAST
            | Kind::TOTAL_LEVEL_AT_LEAST
            | Kind::TELEPORT_SPELLS_ALLOWED
            | Kind::TELEPORT_JEWELLERY_ALLOWED
            | Kind::IN_GROUP => false,
        }
    }

    /// Whether the fact could hold after a bank stop: the carry facts and the Hits gate with the bank's items carried,
    /// and [`Kind::ROOM_FOR`] and the facts that refuse an item always, since a stop can bank anything, worn or not,
    /// room in the bank allowing. Other facts read as [`Fact::test`].
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Bank.java#L533>.
    pub fn test_banked(&self, ctx: &RouteContext<'_>) -> bool {
        if !self.bank_relaxed() {
            return self.test(ctx);
        }
        let state = ctx.account;
        let t = i64::from(self.threshold);
        if self.kind == Kind::CARRIED_AT_LEAST {
            return state.inventory().count_form(NoteForm::BOTH, self.item_id) + state.bank().count(self.item_id) >= t;
        }
        if self.kind == Kind::ROOM_FOR || self.bans_items() {
            return true;
        }
        if self.kind == Kind::WEARING {
            return state.inventory().count_form(NoteForm::BOTH, self.item_id) + state.bank().count(self.item_id) >= 1;
        }
        if self.kind == Kind::CARRYING_MELEE_WEAPON {
            return melee_weapons::carried(state.inventory(), ctx.server_data)
                || melee_weapons::first_banked(state.bank(), ctx.server_data) >= 0;
        }
        if self.food_lifts() {
            return self.test(ctx)
                || (state.stats().base_level(self.skill()) >= self.threshold
                    && meals::best_banked(state.bank(), ctx.server_data) >= 0);
        }
        self.test(ctx)
    }
}

fn item_name(defs: Option<&ItemDefs>, item_id: i32) -> String {
    match defs {
        Some(d) => d.name_of(item_id),
        None => item_id::name_of(item_id),
    }
}

/// Java's record `toString`.
impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Fact[kind={:?}, itemId={}, skill={}, threshold={}, cacheKey={}]",
            self.kind,
            self.item_id,
            self.skill.map_or("null".to_string(), |s| s.name().to_string()),
            self.threshold,
            self.key()
        )
    }
}

/// The account state a [`super::prereq::Prereq`] reads, as a set of [`Fact`]s: threshold comparisons whose truth
/// values are all the condition may depend on. Two accounts on which every declared fact agrees get the same answer
/// from it, so a result can be shared between them. Declaring a fact the condition does not read is harmless; leaving
/// one out lets two accounts that differ in it share a wrong answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EligibilityInputs {
    facts: Vec<Fact>,
    negated_facts: Vec<Fact>,
}

fn distinct(facts: &[Fact]) -> Vec<Fact> {
    let mut out: Vec<Fact> = Vec::with_capacity(facts.len());
    for f in facts {
        if !out.contains(f) {
            out.push(f.clone());
        }
    }
    out
}

impl EligibilityInputs {
    /// A condition that reads no account state.
    pub fn none() -> EligibilityInputs {
        EligibilityInputs::default()
    }

    /// The given facts without duplicates, in order, and which of them the condition needs to be false;
    /// [`EligibilityInputs::none`] for none. `negated` should be a subset of `facts`.
    pub fn of(facts: &[Fact], negated: &[Fact]) -> EligibilityInputs {
        if facts.is_empty() {
            return EligibilityInputs::none();
        }
        EligibilityInputs { facts: distinct(facts), negated_facts: distinct(negated) }
    }

    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    /// Whether any declared fact is of `kind`.
    pub fn any_fact_of_kind(&self, kind: Kind) -> bool {
        self.facts.iter().any(|f| f.kind == kind)
    }

    /// The declared facts the condition needs to be false; empty for an all-positive one.
    pub fn negated_facts(&self) -> &[Fact] {
        &self.negated_facts
    }

    /// The distinct item ids the carry and wear facts name, ascending.
    pub fn item_ids(&self) -> Vec<i32> {
        let mut out: Vec<i32> = self
            .facts
            .iter()
            .filter(|f| f.kind == Kind::CARRIED_AT_LEAST || f.kind == Kind::WEARING)
            .map(|f| f.item_id)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Quest ids whose point rewards add up to at least `min`, picked from the highest reward down so they are few;
    /// every rewarding quest when together they fall short of `min`.
    pub fn quest_ids_for_points(min: i32) -> Vec<i32> {
        let rewards = QuestPoints::REWARDS;
        let mut order: Vec<usize> = (0..rewards.len()).collect();
        order.sort_by(|&a, &b| rewards[b].cmp(&rewards[a]));
        let mut picked = Vec::new();
        let mut sum = 0;
        for q in order {
            if sum >= min {
                break;
            }
            if rewards[q] > 0 {
                picked.push(q as i32);
                sum += rewards[q];
            }
        }
        picked
    }
}
