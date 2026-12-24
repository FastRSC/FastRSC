// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/CaptainBarnaby.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CaptainBarnaby {
    me: Weak<CaptainBarnaby>,
}
impl CaptainBarnaby {
    pub fn new(cx: &Cx) -> Result<Rc<CaptainBarnaby>> {
        Ok(Rc::new_cyclic(|me| CaptainBarnaby { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CaptainBarnaby> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn travel(&self, cx: &Cx, player: Player, n: Npc, option: i32) -> Result<()> {
        if option == 0 {
            npcsay(cx, Some(player), Some(n), &["No I need to stay alive", "I have a wife and family to support"])
                .await?;
        } else if option == 1 {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 30)?))?
                > ((-1) as i64)
            {
                mes(cx, &["You pay 30 gold"])?;
                delay(cx, 3).await?;
                mes(cx, &["You board the ship"])?;
                delay(cx, 3).await?;
                player.teleport_i32_i32_bool(cx, 467, 651, false)?;
                delay(cx, 2).await?;
                mes(cx, &["The ship arrives at Karamja"])?;
                delay(cx, 3).await?;
            } else {
                say(cx, Some(player), Some(n), &["Oh dear I don't seem to have enough money"]).await?;
            }
        }
        Ok(())
    }
}
impl OpLocTrigger for CaptainBarnaby {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 157 {
                if command == "board" {
                    if player.get_y(cx)? != 616 {
                        return Ok(());
                    }
                    let captain: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CAPTAIN_BARNABY.id(), 5)?;
                    if captain.is_some() {
                        nn(&captain)?.initialize_talk_script(cx, player)?;
                    } else {
                        player.message(cx, Some("I need to speak to the captain before boarding the ship."))?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, arg2: Player, arg0: GameObject, arg1: String) -> Result<bool> {
        return Ok(((arg0.get_id(cx)? == 157)
            && nn(&arg0.get_location(cx)?)?.equals(cx, Obj::from(point::location(cx, 536, 617)?))?)
            || ((arg0.get_id(cx)? == 155)
                && nn(&arg0.get_location(cx)?)?.equals(cx, Obj::from(point::location(cx, 531, 617)?))?));
    }
}
impl TalkNpcTrigger for CaptainBarnaby {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Do you want to go on a trip to Karamja?", "The trip will cost you 30 gold"],
            )
            .await?;
            let mut menu: Arr<Option<String>> = arr![
                Some("I'd rather go to Crandor Isle".to_string()),
                Some("Yes please".to_string()),
                Some("No thankyou".to_string()),
            ];
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == (-1))
                || player.get_cache(cx)?.has_key(cx, Some("ned_hired"))?
            {
                menu = arr![Some("Yes please".to_string()), Some("No thankyou".to_string()),];
                // Crandor option is not needed.
                let choice: i32 = multi(cx, player, Some(n), &menu.to_vec()).await?;
                if choice >= 0 {
                    self.travel(cx, player, n, choice + 1).await?;
                }
            } else {
                let choice: i32 = multi(cx, player, Some(n), &menu.to_vec()).await?;
                self.travel(cx, player, n, choice).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CAPTAIN_BARNABY.id());
    }
}
