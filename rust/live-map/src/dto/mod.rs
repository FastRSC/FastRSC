//! `openrsc.livemap.dto`: the bots and what they see, as the map's stream sends them. Each is written as Jackson
//! writes the Java record ([`crate::obj::ToObj`]).

pub mod bot_live_dto;
pub mod map_entity_dto;
pub mod windows_dto;

pub use bot_live_dto::BotLiveDto;
pub use map_entity_dto::MapEntityDto;
pub use windows_dto::WindowsDto;

use crate::obj::{Obj, ToObj};

/// A tile: `x` and `z` are the server's x and y, whose y counts 944 per floor; `floor` is 0 to 3 (Formulae.java:471,
/// `getHeight`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PositionDto {
    pub x: i32,
    pub z: i32,
    pub floor: i32,
}

impl ToObj for PositionDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "PositionDto",
            vec![("x", Obj::Int(self.x)), ("z", Obj::Int(self.z)), ("floor", Obj::Int(self.floor))],
        )
    }
}

/// A projectile in flight from one mob to another, each by server index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectileDto {
    pub sprite: i32,
    pub from: i32,
    pub from_npc: bool,
    pub to: i32,
    pub to_player: bool,
}

impl ToObj for ProjectileDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "ProjectileDto",
            vec![
                ("sprite", Obj::Int(self.sprite)),
                ("from", Obj::Int(self.from)),
                ("fromNpc", Obj::Bool(self.from_npc)),
                ("to", Obj::Int(self.to)),
                ("toPlayer", Obj::Bool(self.to_player)),
            ],
        )
    }
}
