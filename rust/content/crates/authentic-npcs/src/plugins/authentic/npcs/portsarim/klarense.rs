// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/Klarense.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Klarense {
    me: Weak<Klarense>,
}
impl Klarense {
    pub fn new(cx: &Cx) -> Result<Rc<Klarense>> {
        Ok(Rc::new_cyclic(|me| Klarense { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Klarense> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn owns_ship_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let choice: i32 = multi(
            cx,
            player,
            Some(n),
            &[
                "So would you like to sail this ship to Crandor Isle for me?",
                "So what needs fixing on this ship?",
                "What are you going to do now you don't have a ship?",
            ],
        )
        .await?;
        if choice == 0 {
            npcsay(cx, Some(player), Some(n), &["No not me, I'm frightened of dragons"]).await?;
        } else if choice == 1 {
            npcsay(cx, Some(player), Some(n), &["Well the big gaping hole in the hold is the main problem"]).await?;
            npcsay(cx, Some(player), Some(n), &["you'll need a few planks"]).await?;
            npcsay(cx, Some(player), Some(n), &["Hammered in with steel nails"]).await?;
        } else if choice == 2 {
            npcsay(cx, Some(player), Some(n), &["Oh I'll be fine"]).await?;
            npcsay(cx, Some(player), Some(n), &["I've got work as Port Sarim's first life guard"]).await?;
        }
        Ok(())
    }
    pub async fn default_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["You're interested in a trip on the Lumbridge Lady are you?"]).await?;
        npcsay(cx, Some(player), Some(n), &["I admit she looks fine, but she isn't seaworthy right now"]).await?;
        let mut menu: Arr<Option<String>> =
            arr![Some("Do you know when she will be seaworthy".to_string()), Some("Ah well, nevermind".to_string()),];
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 2 {
            menu = arr![
                Some("Do you know when she will be seaworthy".to_string()),
                Some("Would you take me to Crandor Isle when it's ready?".to_string()),
                Some("I don't suppose I could buy it".to_string()),
                Some("Ah well, nevermind".to_string()),
            ];
            let choice: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu.to_vec()).await?; //do not send over
            if choice == 0 {
                say(cx, Some(player), Some(n), &["Do you know when she will be seaworthy?"]).await?;
            } else if choice == 1 {
                say(cx, Some(player), Some(n), &["Would you take me to Crandor Isle when it's ready?"]).await?;
            } else if choice == 2 {
                say(cx, Some(player), Some(n), &["I don't suppose I could buy it"]).await?;
            } else if choice == 3 {
                say(cx, Some(player), Some(n), &["Ah well never mind"]).await?;
            }
            self.travel(cx, player, n, choice).await?;
        } else {
            let choice: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu.to_vec()).await?; //do not send over
            if choice == 0 {
                say(cx, Some(player), Some(n), &["Do you know when she will be seaworthy?"]).await?;
                self.travel(cx, player, n, choice).await?;
            } else if choice == 1 {
                say(cx, Some(player), Some(n), &["Ah well never mind"]).await?;
            }
        }
        Ok(())
    }
    pub async fn travel(&self, cx: &Cx, player: Player, n: Npc, option: i32) -> Result<()> {
        if option == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["No not really", "Port Sarim's shipbuilders aren't very efficient", "So it could be quite a while"],
            )
            .await?;
        } else if option == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Well even if I knew how to get there",
                    "I wouldn't like to risk it",
                    "Especially after to goin to all the effort of fixing the old girl up",
                ],
            )
            .await?;
        } else if option == 2 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "I guess you could",
                    "I'm sure the work needed to do on it wouldn't be too expensive",
                    "How does 2000 gold sound for a price?",
                ],
            )
            .await?;
            let choice: i32 =
                multi(cx, player, Some(n), &["Yep sounds good", "I'm not paying that much for a broken boat"]).await?;
            if choice == 0 {
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 2000 {
                    npcsay(cx, Some(player), Some(n), &["Ok she's all yours"]).await?;
                    // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? < 2000 {
                        return Ok(());
                    }
                    player.get_cache(cx)?.store(cx, Some("owns_ship"), true)?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2000)?))?;
                } else {
                    say(cx, Some(player), Some(n), &["Except I don't have that much money on me"]).await?;
                }
            } else if choice == 1 {
                npcsay(cx, Some(player), Some(n), &["That's Ok, I didn't particularly want to sell anyway"]).await?;
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Klarense {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_cache(cx)?.has_key(cx, Some("owns_ship"))? {
                self.default_dialogue(cx, player, n).await?;
            } else {
                self.owns_ship_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KLARENSE.id());
    }
}
