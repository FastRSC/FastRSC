// Translated from fastrsc/content/plugins/custom/npcs/MasterFisher.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::misc::fishing_cape::FishingCape;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MasterFisher {
    me: Weak<MasterFisher>,
}
impl MasterFisher {
    pub fn new(cx: &Cx) -> Result<Rc<MasterFisher>> {
        Ok(Rc::new_cyclic(|me| MasterFisher { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MasterFisher> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for MasterFisher {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            player.get_config(cx)?.want_missing_guild_greetings(cx)? && (n.get_id(cx)? == NpcId::MASTER_FISHER.id())
        );
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.want_missing_guild_greetings(cx)? && (n.get_id(cx)? == NpcId::MASTER_FISHER.id()) {
                if get_current_level(cx, Some(player), skill::fishing(cx)?.id(cx)?)? < 68 {
                    npcsay(cx, Some(player), Some(n), &["Hello only the top fishers are allowed in here"]).await?;
                    player.message(cx, Some("You need a fishing level of 68 to enter"))?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hello, welcome to the fishing guild",
                            "Please feel free to make use of any of our facilities",
                        ],
                    )
                    .await?;
                }
            }
            if nn(&config(cx)?)?.want_custom_sprites(cx)?
                && (get_max_level(cx, Some(player), skill::fishing(cx)?.id(cx)?)? >= 99)
            {
                if multi(cx, player, Some(n), &["I like your cape", "Thank you"]).await? == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Huh?",
                            "Oh it's just me Fishing cape",
                            "Looks like you're good enough at fishing to have one if you want",
                            "It'll cost you 99,000 coins though",
                        ],
                    )
                    .await?;
                    if multi(cx, player, Some(n), &["Yes please", "No thank you"]).await? == 0 {
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                            >= 99000
                        {
                            mes(cx, &["The Master Fisher takes your coins"])?;
                            delay(cx, 3).await?;
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                > ((-1) as i64)
                            {
                                mes(cx, &["And hands you a Fishing cape"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::FISHING_CAPE.id(), 1)?;
                                player.get_cache(cx)?.set(cx, "fishing_cape_charges", FishingCape::MAX_CHARGES)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "There",
                                        "This cape allows you to form a special bond with sharks.",
                                        "Don't ask me how it works, but just think very hard about sharks,",
                                        "and surround yourself with sharks, and you'll find yourself back here.",
                                        "You might also have a better haul at the fishing trawler.",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[Some(format!(
                                    "You don't have enough coins {}",
                                    (if player.is_male(cx)? { "lad".to_string() } else { "lass".to_string() })
                                ))],
                            )
                            .await?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
