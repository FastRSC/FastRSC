//! `BotLiveDto`: one bot as the map's stream sends it each tick: where it is, how it looks and what it sees. Fields of
//! none, and the empty lists marked so, are left out of the JSON.

use crate::dto::{MapEntityDto, PositionDto, ProjectileDto, WindowsDto};
use crate::obj::{Include, Obj, RecordBuilder, ToObj};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BotLiveDto {
    pub username: String,
    pub status: Option<String>,
    pub script_class: Option<String>,
    pub task: Option<String>,
    pub description: Option<String>,
    pub server_tick: Option<i64>,
    pub position: Option<PositionDto>,
    pub fatigue_percent: Option<f64>,
    pub sleeping: Option<bool>,
    pub in_combat: Option<bool>,
    pub server_index: Option<i32>,
    pub npcs: Option<Vec<MapEntityDto>>,
    pub players: Option<Vec<MapEntityDto>>,
    pub objects: Option<Vec<MapEntityDto>>,
    pub wall_objects: Option<Vec<MapEntityDto>>,
    pub session_id: Option<i64>,
    pub appearance: Option<String>,
    pub dir: Option<i32>,
    pub hits: Option<i32>,
    pub max_hits: Option<i32>,
    pub skulled: Option<bool>,
    pub dmg: Option<i32>,
    pub ground_items: Option<Vec<MapEntityDto>>,
    pub msg: Option<String>,
    pub msg_tick: Option<i64>,
    pub projectiles: Option<Vec<ProjectileDto>>,
    pub bubble: Option<i32>,
    pub bubble_tick: Option<i64>,
    pub dialog: Option<Vec<String>>,
    pub combat_lvl: Option<i32>,
    pub groups: Option<Vec<String>>,
    pub windows: Option<WindowsDto>,
}

impl BotLiveDto {
    pub fn with_appearance(&self, remembered: Option<&str>) -> BotLiveDto {
        match remembered {
            None => self.clone(),
            Some(a) => BotLiveDto { appearance: Some(a.to_string()), ..self.clone() },
        }
    }

    pub fn without_description(&self) -> BotLiveDto {
        BotLiveDto { description: None, ..self.clone() }
    }
}

fn list<T: ToObj>(v: &Option<Vec<T>>) -> Obj {
    v.as_ref().map_or(Obj::Null, |l| Obj::List(l.iter().map(ToObj::to_obj).collect()))
}

impl ToObj for BotLiveDto {
    fn to_obj(&self) -> Obj {
        RecordBuilder::new("BotLiveDto", Include::NonNull)
            .field("username", self.username.as_str())
            .field("status", self.status.clone())
            .field("scriptClass", self.script_class.clone())
            .field("task", self.task.clone())
            .field("description", self.description.clone())
            .field("serverTick", self.server_tick)
            .field("position", self.position.as_ref().map_or(Obj::Null, ToObj::to_obj))
            .field("fatiguePercent", self.fatigue_percent)
            .field("sleeping", self.sleeping)
            .field("inCombat", self.in_combat)
            .field("serverIndex", self.server_index)
            .field("npcs", list(&self.npcs))
            .field("players", list(&self.players))
            .field("objects", list(&self.objects))
            .field("wallObjects", list(&self.wall_objects))
            .field("sessionId", self.session_id)
            .field("appearance", self.appearance.clone())
            .field("dir", self.dir)
            .field("hits", self.hits)
            .field("maxHits", self.max_hits)
            .field("skulled", self.skulled)
            .field("dmg", self.dmg)
            .field("groundItems", list(&self.ground_items))
            .field("msg", self.msg.clone())
            .field("msgTick", self.msg_tick)
            .field_under("projectiles", list(&self.projectiles), Include::NonEmpty)
            .field("bubble", self.bubble)
            .field("bubbleTick", self.bubble_tick)
            .field_under("dialog", list(&self.dialog), Include::NonEmpty)
            .field("combatLvl", self.combat_lvl)
            .field_under("groups", list(&self.groups), Include::NonEmpty)
            .field("windows", self.windows.as_ref().map_or(Obj::Null, ToObj::to_obj))
            .build()
    }
}
