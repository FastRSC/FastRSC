// Translated from fastrsc/content/api/constants/IronmanMode.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(IronmanMode { None, Ironman, Ultimate, Hardcore, Transfer });
impl IronmanMode {
    pub const fn mode(self) -> i32 {
        match self {
            IronmanMode::None => 0,
            IronmanMode::Ironman => 1,
            IronmanMode::Ultimate => 2,
            IronmanMode::Hardcore => 3,
            IronmanMode::Transfer => 4,
        }
    }
    pub const fn id(self) -> i32 {
        self.mode()
    }
}
