//! `MapEntityDto`: an NPC, player, scenery object, wall object or ground item a bot sees. `server_index` is its key
//! within its kind: a mob's server index, an object's tile and direction, a ground item's tile and rank by id in its
//! pile. An `id` of -1 marks landscape scenery or a wall that the bot's view shows gone. The fields past `in_combat`
//! are none when they do not apply, and are left out of the JSON.

use crate::obj::{Include, Obj, RecordBuilder, ToObj};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapEntityDto {
    pub server_index: i32,
    pub id: i32,
    pub name: Option<String>,
    pub x: i32,
    pub z: i32,
    pub in_combat: bool,
    pub dir: Option<i32>,
    pub appearance: Option<String>,
    pub hp: Option<i32>,
    pub max_hp: Option<i32>,
    pub dmg: Option<i32>,
    pub dmg_tick: Option<i64>,
    pub msg: Option<String>,
    pub msg_tick: Option<i64>,
    pub bubble: Option<i32>,
    pub bubble_tick: Option<i64>,
    pub combat_lvl: Option<i32>,
    pub skulled: Option<bool>,
}

impl MapEntityDto {
    /// The six-argument constructor: the rest none.
    pub fn new(server_index: i32, id: i32, name: Option<&str>, x: i32, z: i32, in_combat: bool) -> MapEntityDto {
        MapEntityDto { server_index, id, name: name.map(str::to_string), x, z, in_combat, ..MapEntityDto::default() }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn npc(
        server_index: i32,
        id: i32,
        name: Option<&str>,
        x: i32,
        z: i32,
        in_combat: bool,
        dir: i32,
        hp: Option<i32>,
        max_hp: Option<i32>,
        dmg: Option<i32>,
        dmg_tick: Option<i64>,
        msg: Option<&str>,
        msg_tick: Option<i64>,
    ) -> MapEntityDto {
        MapEntityDto {
            dir: Some(dir),
            hp,
            max_hp,
            dmg,
            dmg_tick,
            msg: msg.map(str::to_string),
            msg_tick,
            ..MapEntityDto::new(server_index, id, name, x, z, in_combat)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn player(
        server_index: i32,
        name: Option<&str>,
        x: i32,
        z: i32,
        in_combat: bool,
        appearance: Option<&str>,
        dir: i32,
        hp: Option<i32>,
        max_hp: Option<i32>,
        dmg: Option<i32>,
        dmg_tick: Option<i64>,
        msg: Option<&str>,
        msg_tick: Option<i64>,
        bubble: Option<i32>,
        bubble_tick: Option<i64>,
        combat_lvl: Option<i32>,
        skulled: Option<bool>,
    ) -> MapEntityDto {
        MapEntityDto {
            dir: Some(dir),
            appearance: appearance.map(str::to_string),
            hp,
            max_hp,
            dmg,
            dmg_tick,
            msg: msg.map(str::to_string),
            msg_tick,
            bubble,
            bubble_tick,
            combat_lvl,
            skulled,
            ..MapEntityDto::new(server_index, 0, name, x, z, in_combat)
        }
    }

    pub fn ground_item(key: i32, id: i32, name: Option<&str>, x: i32, z: i32) -> MapEntityDto {
        MapEntityDto::new(key, id, name, x, z, false)
    }

    pub fn wall(server_index: i32, id: i32, name: Option<&str>, x: i32, z: i32, dir: i32) -> MapEntityDto {
        MapEntityDto { dir: Some(dir), ..MapEntityDto::new(server_index, id, name, x, z, false) }
    }
}

impl ToObj for MapEntityDto {
    fn to_obj(&self) -> Obj {
        RecordBuilder::new("MapEntityDto", Include::NonNull)
            .field("serverIndex", self.server_index)
            .field("id", self.id)
            .field("name", self.name.clone())
            .field("x", self.x)
            .field("z", self.z)
            .field("inCombat", self.in_combat)
            .field("dir", self.dir)
            .field("appearance", self.appearance.clone())
            .field("hp", self.hp)
            .field("maxHp", self.max_hp)
            .field("dmg", self.dmg)
            .field("dmgTick", self.dmg_tick)
            .field("msg", self.msg.clone())
            .field("msgTick", self.msg_tick)
            .field("bubble", self.bubble)
            .field("bubbleTick", self.bubble_tick)
            .field("combatLvl", self.combat_lvl)
            .field("skulled", self.skulled)
            .build()
    }
}
