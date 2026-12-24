// Translated from fastrsc/content/plugins/authentic/npcs/brimhaven/BoatFromBrimhaven.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BoatFromBrimhaven {
    me: Weak<BoatFromBrimhaven>,
}
impl BoatFromBrimhaven {
    pub fn new(cx: &Cx) -> Result<Rc<BoatFromBrimhaven>> {
        Ok(Rc::new_cyclic(|me| BoatFromBrimhaven { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BoatFromBrimhaven> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn talk_to_customs(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), n, &["You need to be searched before you can board"]).await?;
        let sub_opt: i32 = multi(
            cx,
            player,
            n,
            &["Why?", "Search away I have nothing to hide", "You're not putting your hands on my things"],
        )
        .await?;
        if sub_opt == 0 {
            npcsay(cx, Some(player), n, &["Because Kandarin has banned the import of intoxicating spirits"]).await?;
        } else if sub_opt == 1 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KARAMJA_RUM.id(), Some(false))? {
                npcsay(cx, Some(player), n, &["Aha trying to smuggle rum are we?"]).await?;
                mes(cx, &["The customs official confiscates your rum"])?;
                delay(cx, 3).await?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KARAMJA_RUM.id())?))?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Well you've got some odd stuff, but it's all legal",
                        "Now you need to pay a boarding charge of 30 gold",
                    ],
                )
                .await?;
                let pay_opt: i32 =
                    multi_player_npc_bool_strs(cx, player, n, false, &["Ok", "Oh, I'll not bother then"]).await?;
                if pay_opt == 0 {
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 30)?))?
                        != ((-1) as i64)
                    {
                        say(cx, Some(player), n, &["Ok"]).await?;
                        mes(cx, &["You pay 30 gold"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You board the ship"])?;
                        delay(cx, 3).await?;
                        teleport(cx, player, 538, 617)?;
                        player.message(cx, Some("The ship arrives at Ardougne"))?;
                    } else {
                        // not enough money
                        say(cx, Some(player), n, &["Oh dear I don't seem to have enough money"]).await?;
                    }
                } else if pay_opt == 1 {
                    say(cx, Some(player), n, &["Oh I'll not bother then"]).await?;
                }
            }
        } else if sub_opt == 2 {
            npcsay(cx, Some(player), n, &["You're not getting on this ship then"]).await?;
        }
        Ok(())
    }
}
impl OpLocTrigger for BoatFromBrimhaven {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 320) || (obj.get_id(cx)? == 321) {
                if command == "board" {
                    if (player.get_x(cx)? < 467) || (player.get_x(cx)? > 468) {
                        return Ok(());
                    }
                    // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
                    // recordings show.
                    let official: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::CUSTOMS_OFFICIAL.id(), 8)?;
                    if official.is_some() {
                        self.talk_to_customs(cx, player, official).await?;
                    } else {
                        player
                            .message(cx, Some("I need to speak to the customs official before boarding the ship."))?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, arg2: Player, arg0: GameObject, arg1: String) -> Result<bool> {
        return Ok(((arg0.get_id(cx)? == 320)
            && nn(&arg0.get_location(cx)?)?.equals(cx, Obj::from(point::location(cx, 468, 651)?))?)
            || ((arg0.get_id(cx)? == 321)
                && nn(&arg0.get_location(cx)?)?.equals(cx, Obj::from(point::location(cx, 468, 646)?))?));
    }
}
impl TalkNpcTrigger for BoatFromBrimhaven {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let option: i32 =
                multi(cx, player, Some(n), &["Can I board this ship?", "Does Karamja have any unusual customs then?"])
                    .await?;
            if option == 0 {
                self.talk_to_customs(cx, player, Some(n)).await?;
            } else if option == 1 {
                npcsay(cx, Some(player), Some(n), &["I'm not that sort of customs officer"]).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CUSTOMS_OFFICIAL.id());
    }
}
