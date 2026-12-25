//! `openrsc.nav.planner.InputsProbeBot`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::container::{Bank, BankSlot, Holdings, Inventory, InventorySlot, bank, inventory};
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::DEFAULT_GROUP;
use fastrsc_account_data::quest::{MutableQuests, QuestPoints, Quests};
use fastrsc_account_data::stats::{MutableStats, Skill, Stats};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

/// An account described by its planning inputs alone: levels, pack, bank, quest stages and player-cache values. It
/// has no position; wrap it with [`AccountFacts::at`] to give it one.
///
/// Immutable once built. Its containers, stats and quests are built once and the same instances returned on every
/// call.
pub struct InputsProbeBot<'a> {
    server_data: &'a ServerData,
    skills: HashMap<Skill, i32>,
    quests: HashMap<i32, i32>,
    cache: CacheValues,
    inventory: Arc<dyn Inventory>,
    bank: Arc<dyn Bank>,
    groups: Vec<String>,
    stats: OnceLock<Arc<Stats>>,
    quest_sheet: OnceLock<Arc<Quests>>,
}

impl<'a> InputsProbeBot<'a> {
    /// Item maps are amount by item id, `quests` stage by quest id (`-1` complete). A skill's current and base level
    /// are both its `skills` level, 99 when missing; a missing quest is not started. `cache` holds the only
    /// player-cache values the account knows. An id in `equipped` is worn only when `items` carries it.
    ///
    /// The pack and the bank are laid out by ascending item id (InputsProbeBot.java:81, 100).
    ///
    /// Panics when the items need more inventory slots than a pack has.
    pub fn new(
        server_data: &'a ServerData,
        skills: &HashMap<Skill, i32>,
        items: &HashMap<i32, i32>,
        equipped: &HashSet<i32>,
        bank: &HashMap<i32, i32>,
        quests: &HashMap<i32, i32>,
        cache: CacheValues,
    ) -> InputsProbeBot<'a> {
        // A stackable takes one slot and anything else a slot per unit, as the server adds them; a worn item is worn
        // once.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Inventory.java#L128
        let mut inv: Vec<InventorySlot> = Vec::new();
        for (id, amount) in items.iter().map(|(&k, &v)| (k, v)).collect::<BTreeMap<i32, i32>>() {
            if amount <= 0 {
                continue;
            }
            let worn = equipped.contains(&id);
            if server_data.is_stackable(id) {
                inv.push(InventorySlot::unnoted(inv.len() as i32, id, amount, worn));
                continue;
            }
            for i in 0..amount {
                inv.push(InventorySlot::unnoted(inv.len() as i32, id, 1, worn && i == 0));
            }
        }
        let carried = inventory::of_worn_off_pack(&inv, server_data.world().rules().equipment_tab);
        if carried.used_slots() > inventory::CAPACITY {
            panic!("the pack described needs {} slots; an inventory has {}", carried.used_slots(), inventory::CAPACITY);
        }
        let mut banked: Vec<BankSlot> = Vec::new();
        for (id, amount) in bank.iter().map(|(&k, &v)| (k, v)).collect::<BTreeMap<i32, i32>>() {
            if amount > 0 {
                banked.push(BankSlot::new(banked.len() as i32, id, amount));
            }
        }
        InputsProbeBot {
            server_data,
            skills: skills.clone(),
            quests: quests.clone(),
            cache,
            inventory: carried,
            bank: bank::of(&banked),
            groups: vec![DEFAULT_GROUP.to_string()],
            stats: OnceLock::new(),
            quest_sheet: OnceLock::new(),
        }
    }

    /// The pack [`AccountFacts::inventory`] answers, shared: Java hands out the one instance.
    pub fn shared_inventory(&self) -> Arc<dyn Inventory> {
        Arc::clone(&self.inventory)
    }

    /// The bank [`AccountFacts::bank`] answers, shared.
    pub fn shared_bank(&self) -> Arc<dyn Bank> {
        Arc::clone(&self.bank)
    }

    /// The stats [`AccountFacts::stats`] answers, shared.
    pub fn shared_stats(&self) -> Arc<Stats> {
        self.stats();
        Arc::clone(self.stats.get().expect("built above"))
    }

    /// The quests [`AccountFacts::quests`] answers, shared.
    pub fn shared_quests(&self) -> Arc<Quests> {
        self.quests();
        Arc::clone(self.quest_sheet.get().expect("built above"))
    }
}

impl AccountFacts for InputsProbeBot<'_> {
    fn server_data(&self) -> &ServerData {
        self.server_data
    }

    fn online(&self) -> bool {
        true
    }

    fn stats(&self) -> &Stats {
        self.stats.get_or_init(|| {
            let mut ms = MutableStats::new();
            for sk in Skill::VALUES {
                let level = self.skills.get(&sk).copied().unwrap_or(99);
                ms.set_skill(sk.id(), level, level, 0);
            }
            ms.snapshot()
        })
    }

    fn quests(&self) -> &Quests {
        self.quest_sheet.get_or_init(|| {
            let mut mq = MutableQuests::new();
            for (&id, &stage) in &self.quests {
                mq.set_stage(id, stage);
            }
            mq.set_quest_points(QuestPoints::total(|id| self.quests.get(&id).copied().unwrap_or(0)));
            mq.snapshot()
        })
    }

    fn inventory(&self) -> &dyn Inventory {
        &*self.inventory
    }

    fn bank(&self) -> &dyn Bank {
        &*self.bank
    }

    fn owned(&self) -> Holdings<'_> {
        Holdings::new(&*self.inventory, &*self.bank)
    }

    fn pos(&self) -> Point {
        Point::UNKNOWN
    }

    fn cache_values(&self) -> &CacheValues {
        &self.cache
    }

    fn groups(&self) -> &[String] {
        &self.groups
    }

    fn username(&self) -> Option<&str> {
        Some("probe")
    }
}
