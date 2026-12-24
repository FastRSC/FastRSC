//! `Areas` (model/world/Areas.java): the areas content names.

use crate::api::model::world::area::Area;
use crate::cx::{Cx, Statics};
use crate::eng::api::model::world::area::area_new;
use crate::fault::Result;

/// The class's map (Areas.java:10-14): Iban's room alone.
struct Named {
    ibans_room: Area,
}

impl Statics for Named {
    fn init(cx: &Cx) -> Result<Named> {
        Ok(Named { ibans_room: area_new(cx, 796, 799, 3467, 3471)? })
    }
}

/// `Areas.getArea` (Areas.java:16-18): by its name in lower case.
pub fn get_area(cx: &Cx, name: &str) -> Result<Option<Area>> {
    let named = cx.statics::<Named>()?;
    Ok((fastrsc_java::string::to_lower_case(name) == "ibans_room").then_some(named.ibans_room))
}
