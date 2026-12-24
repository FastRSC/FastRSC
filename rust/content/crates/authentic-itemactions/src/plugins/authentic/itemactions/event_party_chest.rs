// Translated from fastrsc/content/plugins/authentic/itemactions/EventPartyChest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
use fastrsc_content_api::ext::java::util::random::Random;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct EventPartyChest {
    me: Weak<EventPartyChest>,
}
impl EventPartyChest {
    pub fn new(cx: &Cx) -> Result<Rc<EventPartyChest>> {
        Ok(Rc::new_cyclic(|me| EventPartyChest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<EventPartyChest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn is_within_chest_notification_range(
        &self,
        cx: &Cx,
        player: Player,
        chest: GameObject,
        p: Option<Point>,
    ) -> Result<bool> {
        return Ok(((((nn(&chest.get_location(cx)?)?.get_x(cx)?
            + (player.get_world(cx)?.event_chest_radius(cx)? * 2))
            >= nn(&p)?.get_x(cx)?)
            && ((nn(&chest.get_location(cx)?)?.get_x(cx)? - (player.get_world(cx)?.event_chest_radius(cx)? * 2))
                <= nn(&p)?.get_x(cx)?))
            && ((nn(&chest.get_location(cx)?)?.get_y(cx)? + (player.get_world(cx)?.event_chest_radius(cx)? * 2))
                >= nn(&p)?.get_y(cx)?))
            && ((nn(&chest.get_location(cx)?)?.get_y(cx)? - (player.get_world(cx)?.event_chest_radius(cx)? * 2))
                <= nn(&p)?.get_y(cx)?));
    }
}
impl UseLocTrigger for EventPartyChest {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        if Some(obj) != player.get_world(cx)?.event_chest(cx)? {
            return Ok(false);
        }
        if (obj.get_id(cx)? != 257) && (obj.get_id(cx)? != 247) {
            return Ok(false);
        }
        // staff_item_partychest off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        if nn(&item.get_def(cx, player.get_world(cx)?)?)?.is_untradable(cx)?
            && (!(player.is_admin(cx)? && staff_rank::item(cx, player, "partychest")?))
        {
            return Ok(false);
        }
        return Ok(true);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.remove(cx, Some(item))? <= ((-1) as i64) {
                return Ok(());
            }
            if nn(&item.get_def(cx, player.get_world(cx)?)?)?.is_untradable(cx)? {
                // Its staff row, a deliberate deviation (design §2, D-staff-audit).
                staff_rank::used(
                    cx,
                    player,
                    "partychest",
                    None,
                    &[
                        Obj::from("event".to_string()),
                        Obj::from("untradable".to_string()),
                        Obj::from(item.get_catalog_id(cx)?),
                        Obj::from(item.get_amount(cx)?),
                    ],
                )?;
            }
            let caught1: Result<()> = async {
                action_sender::send_message(
                    cx,
                    Some(player),
                    None,
                    Some(MessageType::QUEST),
                    Some("You place the item into the chest..."),
                    0,
                    None,
                )?;
                for p in player.get_world(cx)?.get_players(cx)?.to_vec() {
                    if self.is_within_chest_notification_range(cx, player, obj, p.get_location(cx)?)? {
                        action_sender::send_message(
                            cx,
                            Some(p),
                            None,
                            Some(MessageType::QUEST),
                            Some(&format!(
                                "{}@whi@ just dropped: @gre@{}{}",
                                player.get_staff_name(cx)?,
                                nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                (if item.get_amount(cx)? > 1 {
                                    format!(" @whi@({})", data_conversions::number_format(cx, item.get_amount(cx)?)?)
                                } else {
                                    "".to_string()
                                })
                            )),
                            0,
                            None,
                        )?;
                    }
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught1 {
                if e.is(Throwable::Exception) {
                } else {
                    return Err(e);
                }
            }
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_with(
                        cx,
                        player.get_world(cx)?,
                        Some(player),
                        data_conversions::random(cx, 1000, 5000)?,
                        "Event Chest Drop Delay",
                        Rc::new(EventPartyChestAnon1 {
                            outer: self.rc(),
                            obj: obj.clone(),
                            player: player.clone(),
                            item: item.clone(),
                        }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })
    }
}
pub struct EventPartyChestAnon1 {
    outer: Rc<EventPartyChest>,
    obj: GameObject,
    player: Player,
    item: Item,
}
impl SingleEventHooks for EventPartyChestAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let rand: Option<Random> = data_conversions::get_random(&cx.detached())?;
        loop {
            let location: Point = Point::new(
                cx,
                nn(&self.obj.get_location(cx)?)?.get_x(cx)?
                    + nn(&rand)?.next_int_i32(cx, self.player.get_world(cx)?.event_chest_radius(cx)?)?,
                nn(&self.obj.get_location(cx)?)?.get_y(cx)?
                    + nn(&rand)?.next_int_i32(cx, self.player.get_world(cx)?.event_chest_radius(cx)?)?,
            )?;
            if ((nn(&nn(&this.get_owner(cx)?)?.get_world(cx)?.get_tile_point(cx, Some(location))?)?
                .traversal_mask(cx)? as i32)
                & 64)
                != 0
            {
                continue;
            }
            nn(&this.get_owner(cx)?)?.get_world(cx)?.register_item(
                cx,
                GroundItem::new_world_i32_i32_i32_i32_player_bool(
                    cx,
                    nn(&this.get_owner(cx)?)?.get_world(cx)?,
                    self.item.get_catalog_id(cx)?,
                    location.get_x(cx)?,
                    location.get_y(cx)?,
                    self.item.get_amount(cx)?,
                    None,
                    self.item.get_noted(cx)?,
                )?,
            )?;
            break;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.itemactions.EventPartyChest$1"
    }
}
