//! `BotPanelEncoder` and the panel's records: the selected-bot panel's parts, read from an account as the
//! application knows it, logged in or not.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;

use crate::obj::{Include, Obj, RecordBuilder, ToObj};

/// A bot as the selected-bot panel shows it: its skills by name (`xp` in whole points), what it carries and has
/// banked by slot, and its quests by stage. `bank_seen` is false until the bank has been opened, when an empty `bank`
/// says nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct BotPanelDto {
    pub status: Option<String>,
    /// In the order of Java's `HashMap` of the skill names.
    pub skills: Option<Vec<(String, SkillDto)>>,
    pub inventory: Option<Vec<InventoryItemDto>>,
    pub pack_slots_used: i32,
    pub bank: Option<Vec<BankSlotDto>>,
    pub bank_max_size: i32,
    pub bank_seen: bool,
    pub quests: Option<Vec<QuestDto>>,
    pub quest_points: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillDto {
    pub level: i32,
    pub max_level: i32,
    pub xp: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryItemDto {
    pub slot: i32,
    pub id: i32,
    pub amount: i32,
    pub equipped: bool,
    pub noted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankSlotDto {
    pub slot: i32,
    pub id: i32,
    pub amount: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestDto {
    pub id: i32,
    pub name: Option<String>,
    pub stage: i32,
    pub miniquest: bool,
    pub stage_label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntityCountsDto {
    pub npcs: i32,
    pub players: i32,
    pub objects: i32,
    pub wall_objects: i32,
    pub ground_items: i32,
}

fn list<T: ToObj>(v: &Option<Vec<T>>) -> Obj {
    v.as_ref().map_or(Obj::Null, |l| Obj::List(l.iter().map(ToObj::to_obj).collect()))
}

impl ToObj for BotPanelDto {
    fn to_obj(&self) -> Obj {
        let skills = self
            .skills
            .as_ref()
            .map_or(Obj::Null, |s| Obj::Map(s.iter().map(|(k, v)| (k.clone(), v.to_obj())).collect()));
        RecordBuilder::new("BotPanelDto", Include::NonNull)
            .field("status", self.status.clone())
            .field("skills", skills)
            .field("inventory", list(&self.inventory))
            .field("packSlotsUsed", self.pack_slots_used)
            .field("bank", list(&self.bank))
            .field("bankMaxSize", self.bank_max_size)
            .field("bankSeen", self.bank_seen)
            .field("quests", list(&self.quests))
            .field("questPoints", self.quest_points)
            .build()
    }
}

impl ToObj for SkillDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "SkillDto",
            vec![("level", Obj::Int(self.level)), ("maxLevel", Obj::Int(self.max_level)), ("xp", Obj::Long(self.xp))],
        )
    }
}

impl ToObj for InventoryItemDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "InventoryItemDto",
            vec![
                ("slot", Obj::Int(self.slot)),
                ("id", Obj::Int(self.id)),
                ("amount", Obj::Int(self.amount)),
                ("equipped", Obj::Bool(self.equipped)),
                ("noted", Obj::Bool(self.noted)),
            ],
        )
    }
}

impl ToObj for BankSlotDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "BankSlotDto",
            vec![("slot", Obj::Int(self.slot)), ("id", Obj::Int(self.id)), ("amount", Obj::Int(self.amount))],
        )
    }
}

impl ToObj for QuestDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "QuestDto",
            vec![
                ("id", Obj::Int(self.id)),
                ("name", self.name.clone().into()),
                ("stage", Obj::Int(self.stage)),
                ("miniquest", Obj::Bool(self.miniquest)),
                ("stageLabel", self.stage_label.clone().into()),
            ],
        )
    }
}

impl ToObj for EntityCountsDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "EntityCountsDto",
            vec![
                ("npcs", Obj::Int(self.npcs)),
                ("players", Obj::Int(self.players)),
                ("objects", Obj::Int(self.objects)),
                ("wallObjects", Obj::Int(self.wall_objects)),
                ("groundItems", Obj::Int(self.ground_items)),
            ],
        )
    }
}

/// `bank_seen`: whether the bank has been opened, so that `s`'s bank is what it holds.
pub fn panel(s: &dyn AccountFacts, status: &str, bank_seen: bool) -> BotPanelDto {
    BotPanelDto {
        status: Some(status.to_string()),
        skills: Some(skills(s)),
        inventory: Some(inventory(s)),
        pack_slots_used: s.inventory().used_slots(),
        bank: Some(bank(s)),
        bank_max_size: s.bank().capacity(),
        bank_seen,
        quests: Some(quests(s)),
        quest_points: s.quests().quest_points(),
    }
}

/// By skill name, in the order of Java's `HashMap` of them; the server counts experience in quarter points (level 2
/// at 332), the panel in whole ones.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/constants/Skills.java#L39">Skills.originalCurveExperienceArray</a>
pub fn skills(s: &dyn AccountFacts) -> Vec<(String, SkillDto)> {
    let st = s.stats();
    let mut out = fastrsc_java::map::HashMap::new();
    for sk in Skill::VALUES {
        out.put(
            sk.name().to_string(),
            SkillDto { level: st.level(sk), max_level: st.base_level(sk), xp: st.xp(sk) / 4 },
        );
    }
    out.iter().map(|(k, v)| (k.clone(), *v)).collect()
}

pub fn inventory(s: &dyn AccountFacts) -> Vec<InventoryItemDto> {
    s.inventory()
        .slots()
        .iter()
        .enumerate()
        .map(|(i, it)| InventoryItemDto {
            slot: i as i32,
            id: it.item,
            amount: it.amount,
            equipped: it.equipped(),
            noted: it.noted(),
        })
        .collect()
}

pub fn bank(s: &dyn AccountFacts) -> Vec<BankSlotDto> {
    s.bank()
        .slots()
        .iter()
        .enumerate()
        .map(|(i, it)| BankSlotDto { slot: i as i32, id: it.item, amount: it.amount })
        .collect()
}

/// Every quest in [`QuestId`]'s order.
pub fn quests(s: &dyn AccountFacts) -> Vec<QuestDto> {
    QuestId::VALUES
        .iter()
        .map(|q| QuestDto {
            id: q.id(),
            name: Some(q.display_name().to_string()),
            stage: s.quests().stage(q.id()),
            miniquest: false,
            stage_label: None,
        })
        .collect()
}
