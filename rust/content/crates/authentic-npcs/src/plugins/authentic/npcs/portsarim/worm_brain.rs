// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/WormBrain.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WormBrain {
    me: Weak<WormBrain>,
}
impl WormBrain {
    pub fn new(cx: &Cx) -> Result<Rc<WormBrain>> {
        Ok(Rc::new_cyclic(|me| WormBrain { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WormBrain> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn default_conversation(&self, cx: &Cx, player: Player, npc: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), npc, &["Me not sure. Me pick some stuff up and take it away"]).await?;
        say(cx, Some(player), npc, &["Well, did the stuff belong to you?"]).await?;
        npcsay(cx, Some(player), npc, &["Umm...no"]).await?;
        say(cx, Some(player), npc, &["Well, that would be why then"]).await?;
        npcsay(cx, Some(player), npc, &["Oh, right"]).await?;
        Ok(())
    }
    pub async fn dragon_slayer_conversation(&self, cx: &Cx, player: Player, npc: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), npc, &["So? Why should I be giving it to you? What you do for Wormbrain?"]).await?;
        let option: i32 = multi(
            cx,
            player,
            npc,
            &[
                "I'm not going to do anything for you. Forget it",
                "I'll let you live. I could just kill you",
                "I suppose I could pay you for the map piece ...",
                "Where did you get the map piece from?",
            ],
        )
        .await?;
        if option == 0 {
            npcsay(cx, Some(player), npc, &["Be dat way then"]).await?;
        } else if option == 1 {
            npcsay(cx, Some(player), npc, &["Ha! Me in here and you out dere. You not get map piece"]).await?;
        } else if option == 2 {
            say(cx, Some(player), npc, &["Say, 500 coins?"]).await?;
            npcsay(cx, Some(player), npc, &["Me not stooped, it worth at least 10,000 coins!"]).await?;
            self.dragon_slayer_payment_option(cx, player, npc).await?;
        } else if option == 3 {
            npcsay(
                cx,
                Some(player),
                npc,
                &["We rob house of stupid wizard. She very old, not put up much fight at all. Hahaha!"],
            )
            .await?;
            say(cx, Some(player), npc, &["Uh ... Hahaha"]).await?;
            npcsay(
                cx,
                Some(player),
                npc,
                &[
                    "Her house full of pictures of a city on island and old pictures of people",
                    "Me not recognise island",
                    "Me find map piece",
                    "Me not know what it is, but it in locked box so me figure it important",
                    "But, by the time me get box open, other goblins gone",
                    "Then me not run fast enough and guards catch me",
                    "But now you want map piece so must be special! What do for me to get it?",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn dragon_slayer_payment_option(&self, cx: &Cx, player: Player, npc: Option<Npc>) -> Result<()> {
        let option: i32 =
            multi(cx, player, npc, &["You must be joking! Forget it", "Aright then, 10,000 it is"]).await?;
        if option == 0 {
            npcsay(cx, Some(player), npc, &["Fine, you not get map piece"]).await?;
        } else if option == 1 {
            if ifheld(cx, player, ItemId::COINS.id(), 10000)? {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 10000)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("You buy the map piece from Wormbrain"))?;
                npcsay(cx, Some(player), npc, &["Fank you very much! Now me can bribe da guards, hehehe"]).await?;
                give(cx, Some(player), ItemId::MAP_PIECE_1.id(), 1)?;
            } else {
                say(cx, Some(player), npc, &["Oops, I don't have enough on me"]).await?;
                npcsay(cx, Some(player), npc, &["Comes back when you has enough"]).await?;
            }
        }
        Ok(())
    }
}
impl OpBoundTrigger for WormBrain {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((player.get_config(cx)?.want_barter_wormbrains(cx)? && (obj.get_id(cx)? == 30))
            && (obj.get_x(cx)? == 283))
            && (obj.get_y(cx)? == 665));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((nn(&config(cx)?)?.want_barter_wormbrains(cx)? && (obj.get_id(cx)? == 30)) && (obj.get_x(cx)? == 283))
                && (obj.get_y(cx)? == 665)
            {
                let n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WORMBRAIN.id(), 10)?;
                if n.is_some() {
                    mes(cx, &["...you knock on the cell door"])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), n, &["Whut you want?"]).await?;
                    let options: List<String> = List::new();
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? >= 2)
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP_PIECE_1.id(), Some(false))?)
                    {
                        options.add("I believe you've got a piece of a map that I need".to_string());
                    }
                    options.add("What are you in for?".to_string());
                    options.add("Sorry, thought this was a zoo".to_string());
                    let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                    let option: i32 = multi(cx, player, n, &options.to_array_into(&final_options).to_vec()).await?;
                    if option == 0 {
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)?
                            >= 2)
                            && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MAP_PIECE_1.id(),
                                Some(false),
                            )?)
                        {
                            self.dragon_slayer_conversation(cx, player, n).await?;
                        } else {
                            self.default_conversation(cx, player, n).await?;
                        }
                    } else if option == 1 {
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)?
                            >= 2)
                            && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MAP_PIECE_1.id(),
                                Some(false),
                            )?)
                        {
                            self.default_conversation(cx, player, n).await?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
