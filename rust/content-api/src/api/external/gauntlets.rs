// Translated from fastrsc/content/api/external/Gauntlets.java by tools/content-tools (RustPort); not edited by hand.

use crate::api::constants::item_id::ItemId;
#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(Gauntlets { STEEL, GOLDSMITHING, COOKING, CHAOS });
/// The static fields of `Gauntlets` that are no constants, one set per world.
pub struct GauntletsStatics {
    pub by_id: Field<Map<i32, Gauntlets>>,
}
impl Statics for GauntletsStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_by_id: Map<i32, Gauntlets> = Map::hash();
        for enchantment in Gauntlets::values().to_vec() {
            if st_by_id.put(enchantment.id(), enchantment).is_some() {
                return Err(Fault::with(
                    Throwable::IllegalArgumentException,
                    format!("duplicate id: {}", enchantment.id()),
                ));
            }
        }
        Ok(GauntletsStatics { by_id: Field::new(st_by_id) })
    }
}
impl Gauntlets {
    pub const fn id(self) -> i32 {
        match self {
            Gauntlets::STEEL => 0,
            Gauntlets::GOLDSMITHING => 1,
            Gauntlets::COOKING => 2,
            Gauntlets::CHAOS => 3,
        }
    }
    pub const fn catalog_id(self) -> i32 {
        match self {
            Gauntlets::STEEL => ItemId::STEEL_GAUNTLETS.id(),
            Gauntlets::GOLDSMITHING => ItemId::GAUNTLETS_OF_GOLDSMITHING.id(),
            Gauntlets::COOKING => ItemId::GAUNTLETS_OF_COOKING.id(),
            Gauntlets::CHAOS => ItemId::GAUNTLETS_OF_CHAOS.id(),
        }
    }
    pub fn get_by_id(cx: &Cx, id: i32) -> Result<Gauntlets> {
        return Ok(cx.statics::<GauntletsStatics>()?.by_id.get().get_or_default(&id, Gauntlets::STEEL));
    }
}
