#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.constants.AppearanceSlots`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AppearanceSlots(pub Handle);
handle!(AppearanceSlots);
pub const AMULET: i32 = 10;
pub const ANY: i32 = -1;
pub const BODY: i32 = 6;
pub const BOOTS: i32 = 9;
pub const CAPE: i32 = 11;
pub const GLOVES: i32 = 8;
pub const HAT: i32 = 5;
pub const HEAD: i32 = 0;
pub const LEGS: i32 = 7;
pub const MORPHING_RING: i32 = 13;
pub const NPC: i32 = -2;
pub const PANTS: i32 = 2;
pub const SHIELD: i32 = 3;
pub const SHIRT: i32 = 1;
pub const WEAPON: i32 = 4;
