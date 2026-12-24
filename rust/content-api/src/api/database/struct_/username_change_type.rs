// Translated from fastrsc/content/api/database/struct/UsernameChangeType.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(UsernameChangeType {
    NOT_RENAMED,
    VOLUNTARY,
    INAPPROPRIATE,
    CAPITALIZATION,
    RELEASED,
    INVALID,
    REMOVE_FORMER_NAME
});
/// The static fields of `UsernameChangeType` that are no constants, one set per world.
pub struct UsernameChangeTypeStatics {
    pub by_id: Field<Map<i32, UsernameChangeType>>,
}
impl Statics for UsernameChangeTypeStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_by_id: Map<i32, UsernameChangeType> = Map::hash();
        for change_type in UsernameChangeType::values().to_vec() {
            if st_by_id.put(change_type.id(), change_type).is_some() {
                return Err(Fault::with(
                    Throwable::IllegalArgumentException,
                    format!("duplicate id: {}", change_type.id()),
                ));
            }
        }
        Ok(UsernameChangeTypeStatics { by_id: Field::new(st_by_id) })
    }
}
impl UsernameChangeType {
    pub const fn change_type(self) -> i32 {
        match self {
            UsernameChangeType::NOT_RENAMED => -1,
            UsernameChangeType::VOLUNTARY => 0,
            UsernameChangeType::INAPPROPRIATE => 1,
            UsernameChangeType::CAPITALIZATION => 2,
            UsernameChangeType::RELEASED => 3,
            UsernameChangeType::INVALID => 4,
            UsernameChangeType::REMOVE_FORMER_NAME => 5,
        }
    }
    pub const fn id(self) -> i32 {
        self.change_type()
    }
    pub fn get_by_id(cx: &Cx, id: i32) -> Result<UsernameChangeType> {
        return Ok(cx
            .statics::<UsernameChangeTypeStatics>()?
            .by_id
            .get()
            .get_or_default(&id, UsernameChangeType::NOT_RENAMED));
    }
}
