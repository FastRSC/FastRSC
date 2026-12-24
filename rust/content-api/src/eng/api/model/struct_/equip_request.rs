//! `EquipRequest` (model/struct/EquipRequest.java): what a wear reads.

use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::struct_::equip_request::{EquipRequest, RequestType};
use crate::cx::Cx;
use crate::eng::objects::WearRequest;
use crate::fault::Result;
use std::cell::Cell;

/// `new EquipRequest(player, item, type, sound)` (EquipRequest.java:20-25).
pub fn equip_request_new(
    cx: &Cx,
    player: Player,
    item: Option<Item>,
    type_: RequestType,
    sound: bool,
) -> Result<EquipRequest> {
    Ok(cx.content().heap.alloc(WearRequest {
        player: Some(player),
        item,
        sound: Cell::new(sound),
        request_type: i32::from(type_ == RequestType::FROM_BANK),
        inventory_slot: 0,
        other_slot: 0,
    }))
}

pub fn equip_request_player(cx: &Cx, this: EquipRequest) -> Result<Option<Player>> {
    Ok(cx.content().heap.get::<WearRequest>(this.0)?.player)
}
