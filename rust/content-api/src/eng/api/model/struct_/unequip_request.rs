//! `UnequipRequest` (model/struct/UnequipRequest.java): what a removal reads.

use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::struct_::unequip_request::{RequestType, UnequipRequest};
use crate::cx::Cx;
use crate::eng::objects::WearRequest;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result};
use std::cell::Cell;

/// `new UnequipRequest(player, item, type, sound)` (UnequipRequest.java:21-33): a request to check the equipment
/// tab names its source by the world's.
pub fn unequip_request_new(
    cx: &Cx,
    player: Option<Player>,
    item: Option<Item>,
    type_: RequestType,
    sound: bool,
) -> Result<UnequipRequest> {
    let request_type = match type_ {
        RequestType::FROM_INVENTORY => 0,
        RequestType::FROM_EQUIPMENT => 1,
        RequestType::FROM_BANK => 2,
        RequestType::CHECK_IF_EQUIPMENT_TAB => {
            handles::player_id(player.ok_or_else(Fault::null)?)?;
            i32::from(world(cx, |w| w.config.custom.want_equipment_tab))
        }
    };
    Ok(cx.content().heap.alloc(WearRequest {
        player,
        item,
        sound: Cell::new(sound),
        request_type,
        inventory_slot: 0,
        other_slot: -1,
    }))
}

pub fn unequip_request_player(cx: &Cx, this: UnequipRequest) -> Result<Option<Player>> {
    Ok(cx.content().heap.get::<WearRequest>(this.0)?.player)
}

pub fn unequip_request_item(cx: &Cx, this: UnequipRequest) -> Result<Option<Item>> {
    Ok(cx.content().heap.get::<WearRequest>(this.0)?.item)
}
