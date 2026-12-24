use std::collections::BTreeSet;

use super::{DropTable, NpcDropsFormat, TableId};
use crate::config::ServerConfig;
use crate::ordered::OrderedMap;

/// Upstream's `NpcDrops` after `load()` (constants/NpcDrops.java:46-68): the drop table of each NPC id, the bone
/// classes, the shared tables and bad-luck mitigation. Upstream builds them in code; here they come from a table
/// extracted from the reference ([`NpcDropsFormat`]). What it holds depends on `want_openpk_points` and
/// `want_custom_quests` alone, both in the image key.
///
/// `tables`: `npcDrops`, by NPC id; an NPC without one drops nothing but its bones
///
/// `kbd_custom`: `kbdTableCustom`, `None` without `want_custom_quests`
///
/// `bad_luck`: `badLuckMitigation`, `None` without `want_custom_quests`
#[derive(Clone, Debug, PartialEq)]
pub struct NpcDrops {
    /// Every table, each at its [`TableId`].
    pub arena: Vec<DropTable>,
    pub tables: OrderedMap<i32, TableId>,
    pub boneless: BTreeSet<i32>,
    pub bat_boned: BTreeSet<i32>,
    pub big_boned: BTreeSet<i32>,
    pub dragons: BTreeSet<i32>,
    pub ashes: BTreeSet<i32>,
    pub herb: Option<TableId>,
    pub mega_rare: Option<TableId>,
    pub rare: Option<TableId>,
    pub ultra_rare: Option<TableId>,
    pub rune: Option<TableId>,
    pub dragon: Option<TableId>,
    pub arrows_runes: Option<TableId>,
    pub kbd_custom: Option<TableId>,
    pub bad_luck: Option<BadLuck>,
}

/// `BadLuckMitigation`'s table (content/BadLuckMitigation.java:11): per `<dropTableId>_<item>`, the roll modifiers as
/// kill-count bound and modifier, in the iteration order of the `HashMap` upstream fills, which is what
/// `getRollModifier`'s first-match loop walks (:35-39).
#[derive(Clone, Debug, PartialEq)]
pub struct BadLuck {
    pub modifiers: OrderedMap<String, Vec<[i32; 2]>>,
}

impl BadLuck {
    /// `shouldMitigateBadLuck`.
    pub fn mitigates(&self, drop_table_id: &str, item_id: i32) -> bool {
        self.modifiers.contains_key(&format!("{drop_table_id}_{item_id}"))
    }

    /// `getRollModifier` for a kill count already read: the first bound the count is at or under.
    pub fn modifier(&self, drop_table_id: &str, item_id: i32, kills: i32) -> i32 {
        let Some(entries) = self.modifiers.get(&format!("{drop_table_id}_{item_id}")) else { return 0 };
        entries.iter().find(|e| kills <= e[0]).map_or(0, |e| e[1])
    }
}

impl NpcDrops {
    /// The table `id` names.
    pub fn get(&self, id: TableId) -> &DropTable {
        &self.arena[id]
    }

    /// `NpcDrops.getDropTable`: `None` for an NPC with no table.
    pub fn table(&self, npc_id: i32) -> Option<&DropTable> {
        self.tables.get(&npc_id).map(|&id| self.get(id))
    }

    /// The tables a world of `config` loads.
    pub fn for_config(config: &ServerConfig) -> &'static NpcDrops {
        NpcDropsFormat::variant(config.custom.want_openpk_points, config.custom.want_custom_quests)
    }
}
