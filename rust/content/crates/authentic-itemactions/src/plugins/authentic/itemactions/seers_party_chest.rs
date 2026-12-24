// Translated from fastrsc/content/plugins/authentic/itemactions/SeersPartyChest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::database::impl_::mysql::queries::logging::generic_log::GenericLog;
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

pub struct SeersPartyChest {
    me: Weak<SeersPartyChest>,
}
impl SeersPartyChest {
    pub fn new(cx: &Cx) -> Result<Rc<SeersPartyChest>> {
        Ok(Rc::new_cyclic(|me| SeersPartyChest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SeersPartyChest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseLocTrigger for SeersPartyChest {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        if (obj.get_id(cx)? != 18) && (obj.get_id(cx)? != 17) {
            return Ok(false);
        }
        if !nn(&obj.get_location(cx)?)?.is_in_seers_party_hall(cx)? {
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
                        Obj::from("seers".to_string()),
                        Obj::from("untradable".to_string()),
                        Obj::from(item.get_catalog_id(cx)?),
                        Obj::from(item.get_amount(cx)?),
                    ],
                )?;
            }
            action_sender::send_message(
                cx,
                Some(player),
                None,
                Some(MessageType::QUEST),
                Some("You place the item into the chest..."),
                0,
                None,
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                GenericLog::new(
                    cx,
                    player.get_world(cx)?,
                    Some(player),
                    &format!(
                        "{} placed {} x{} into the Seers Party Chest at {}",
                        player.get_username(cx)?,
                        nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                        data_conversions::number_format(cx, item.get_amount(cx)?)?,
                        nn(&player.get_location(cx)?)?.to_string(cx)?
                    ),
                )?
                .into(),
            )?;
            let upstairs: bool = nn(&player.get_location(cx)?)?.is_in_seers_party_hall_upstairs(cx)?;
            for p in player.get_world(cx)?.get_players(cx)?.to_vec() {
                if (upstairs && nn(&p.get_location(cx)?)?.is_in_seers_party_hall_upstairs(cx)?)
                    || ((!upstairs) && nn(&p.get_location(cx)?)?.is_in_seers_party_hall_downstairs(cx)?)
                {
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
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_with(
                        cx,
                        player.get_world(cx)?,
                        Some(player),
                        data_conversions::random(cx, 1000, 5000)?,
                        "Seers Party Hall Drop Delay",
                        Rc::new(SeersPartyChestAnon1 {
                            outer: self.rc(),
                            upstairs: upstairs.clone(),
                            item: item.clone(),
                            player: player.clone(),
                        }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })
    }
}
pub struct SeersPartyChestAnon1 {
    outer: Rc<SeersPartyChest>,
    upstairs: bool,
    item: Item,
    player: Player,
}
impl SingleEventHooks for SeersPartyChestAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let rand: Option<Random> = data_conversions::get_random(&cx.detached())?;
        loop {
            let location: Point = if self.upstairs {
                Point::new(cx, nn(&rand)?.next_int_i32(cx, 11)? + 490, nn(&rand)?.next_int_i32(cx, 8)? + 1408)?
            } else {
                Point::new(cx, nn(&rand)?.next_int_i32(cx, 11)? + 490, nn(&rand)?.next_int_i32(cx, 8)? + 464)?
            };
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
            nn(&this.get_owner(cx)?)?.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                GenericLog::new(
                    cx,
                    nn(&this.get_owner(cx)?)?.get_world(cx)?,
                    Some(self.player),
                    &format!(
                        "{} x{} spawned in Seers Party Hall at {} (original dropper: {})",
                        nn(&self.item.get_def(cx, nn(&this.get_owner(cx)?)?.get_world(cx)?)?)?.get_name(cx)?,
                        data_conversions::number_format(cx, self.item.get_amount(cx)?)?,
                        location.to_java_string(cx)?,
                        self.player.get_username(cx)?
                    ),
                )?
                .into(),
            )?;
            break;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.itemactions.SeersPartyChest$1"
    }
}
