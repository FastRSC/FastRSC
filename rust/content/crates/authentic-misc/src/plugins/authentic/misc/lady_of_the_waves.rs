// Translated from fastrsc/content/plugins/authentic/misc/LadyOfTheWaves.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LadyOfTheWaves {
    me: Weak<LadyOfTheWaves>,
}
impl LadyOfTheWaves {
    pub const SHIP_LADY_OF_THE_WAVES_FRONT: i32 = 780;
    pub const SHIP_LADY_OF_THE_WAVES_BACK: i32 = 781;
    pub fn new(cx: &Cx) -> Result<Rc<LadyOfTheWaves>> {
        Ok(Rc::new_cyclic(|me| LadyOfTheWaves { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LadyOfTheWaves> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn sail(&self, cx: &Cx, player: Player, option: i32) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SHIP_TICKET.id(), Some(false))? {
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SHIP_TICKET.id())?))?;
            mes(cx, &["@yel@Captain: Thanks for the ticket, let's set sail!"])?;
            delay(cx, 2).await?;
            mes(cx, &["You board the ship and it sails off."])?;
            delay(cx, 2).await?;
            if option == 0 {
                player.teleport(cx, 545, 703)?;
                player.message(cx, Some("Before you know it, you're in Khazard Port."))?;
            } else if option == 1 {
                player.teleport(cx, 269, 640)?;
                player.message(cx, Some("Before you know it, you're in Port Sarim."))?;
            }
        } else {
            mes(cx, &["The captain shakes his head."])?;
            delay(cx, 2).await?;
            mes(cx, &["@yel@Captain: Sorry Bwana, but you need a ticket!"])?;
            delay(cx, 2).await?;
            mes(cx, &["@yel@Captain: You can get one in Shilo Village "])?;
            delay(cx, 2).await?;
            mes(cx, &["@yel@Captain: Just above the fishing shop. "])?;
            delay(cx, 2).await?;
        }
        Ok(())
    }
}
impl OpLocTrigger for LadyOfTheWaves {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == LadyOfTheWaves::SHIP_LADY_OF_THE_WAVES_FRONT)
            || (obj.get_id(cx)? == LadyOfTheWaves::SHIP_LADY_OF_THE_WAVES_BACK));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == LadyOfTheWaves::SHIP_LADY_OF_THE_WAVES_FRONT)
                || (obj.get_id(cx)? == LadyOfTheWaves::SHIP_LADY_OF_THE_WAVES_BACK)
            {
                player.message(cx, Some("This ship looks like it might take you somewhere."))?;
                player.message(cx, Some("The captain shouts down,"))?;
                player.message(cx, Some("@yel@Captain: Where would you like to go?"))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Khazard Port", "Port Sarim", "No where thanks!"]).await?;
                if menu == 0 {
                    self.sail(cx, player, menu).await?;
                } else if menu == 1 {
                    self.sail(cx, player, menu).await?;
                } else if menu == 2 {
                    say(cx, Some(player), None, &["No where thanks!"]).await?;
                    player.message(cx, Some("@yel@Captain: Ok, come back if you change your mind."))?;
                }
            }
            Ok(())
        })
    }
}
