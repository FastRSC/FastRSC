// Translated from fastrsc/content/plugins/authentic/npcs/edgeville/BrotherJered.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BrotherJered {
    me: Weak<BrotherJered>,
}
impl BrotherJered {
    pub fn new(cx: &Cx) -> Result<Rc<BrotherJered>> {
        Ok(Rc::new_cyclic(|me| BrotherJered { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BrotherJered> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn prayer_cape(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        rune_script::npcsay(
            cx,
            &[
                "Ah yes",
                "This cape shows devotion to Saradomin",
                "It is customarily given to those who are truly committed",
            ],
        )
        .await?;
        if player.get_skills(cx)?.get_max_stat(cx, skill::prayer(cx)?.id(cx)?)? < 99 {
            return Ok(());
        }
        rune_script::npcsay(cx, &["It looks like you might be worthy to be the next recipient"]).await?;
        let mut choice: i32 = 1;
        while choice == 1 {
            choice = rune_script::multi(cx, &["Wow, what an honor", "What can it do?"]).await?;
            if choice == 1 {
                rune_script::npcsay(
                    cx,
                    &[
                        "By wearing this cape, you show your devotion to the gods",
                        "Your prayers to the gods will endure longer",
                        "Also, when you show your respect to the deceased...",
                        "...you will receive additional favor from the gods",
                    ],
                )
                .await?;
            }
        }
        if choice == 0 {
            rune_script::npcsay(
                cx,
                &[
                    "I will bestow upon you a similar cape to the one I wear",
                    "All I ask in return is that you donate 99,000 coins to the monastery",
                    "So that we may continue the good works of Saradomin",
                    "What say you?",
                ],
            )
            .await?;
            if rune_script::multi(cx, &["Sounds fair enough", "No thankyou"]).await? == 0 {
                if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                    rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                    rune_script::mes(cx, &["Brother Jered accepts your generous donation"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["And gives a cape exactly like the one he is wearing"])?;
                    rune_script::give(cx, ItemId::PRAYER_CAPE.id(), 1)?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["May Saradomin's light illuminate your path"]).await?;
                } else {
                    rune_script::say(cx, &["Except I don't have enough coins on me", "I'll have to come back later"])
                        .await?;
                    rune_script::npcsay(cx, &["I will be here", "Gods be with you"]).await?;
                }
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for BrotherJered {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let options: List<String> = List::new();
            options.add("What can you do to help a bold adventurer like myself?".to_string());
            options.add("Praise be to Saradomin".to_string());
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                options.add("That cape is quite extravagant for a monk".to_string());
            }
            let option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
            if option == 0 {
                if (!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNBLESSED_HOLY_SYMBOL.id(),
                    Some(false),
                )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(),
                    Some(false),
                )?) {
                    rune_script::npcsay(
                        cx,
                        &[
                            "If you have a silver star",
                            "Which is the holy symbol of Saradomin",
                            "Then I can bless it",
                            "Then if you are wearing it",
                            "It will help you when you are praying",
                        ],
                    )
                    .await?;
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNBLESSED_HOLY_SYMBOL.id(),
                    Some(false),
                )? {
                    rune_script::npcsay(cx, &["Well I can bless that star of Saradomin you have"]).await?;
                    let sub_option: i32 =
                        rune_script::multi_bool_strs(cx, false, &["Yes Please", "No thankyou"]).await?;
                    //do not send over
                    if sub_option == 0 {
                        // The symbol may be gone by the end of the menu, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNBLESSED_HOLY_SYMBOL.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        rune_script::say(cx, &["Yes Please"]).await?;
                        rune_script::mes(cx, &["You give Jered the symbol"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Jered closes his eyes and places his hand on the symbol"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["He softly chants"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Jered passes you the holy symbol"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::give(cx, ItemId::HOLY_SYMBOL_OF_SARADOMIN.id(), 1)?;
                    } else if sub_option == 1 {
                        rune_script::say(cx, &["No Thankyou"]).await?;
                    }
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(),
                    Some(false),
                )? {
                    rune_script::npcsay(
                        cx,
                        &["Well if you put a string on that holy symbol", "I can bless it for you\""],
                    )
                    .await?;
                }
            } else if option == 1 {
                rune_script::npcsay(cx, &["Yes praise he who brings life to this world"]).await?;
            } else if nn(&config(cx)?)?.want_custom_sprites(cx)? && (option == 2) {
                self.prayer_cape(cx, player, npc).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::BROTHER_JERED.id());
    }
}
impl UseNpcTrigger for BrotherJered {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_HERBALIST.id() {
                if !player.get_cache(cx)?.has_key(cx, Some("herbalistcrown"))? {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I see you have an uncharged crown",
                            "Capable of purifying herbs back into nature",
                            "I will charge it for you",
                        ],
                    )
                    .await?;
                    player.get_cache(cx)?.set(cx, "herbalistcrown", 0)?;
                } else {
                    rune_script::npcsay(cx, &["Your crown already holds charges"]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::BROTHER_JERED.id())
            && (item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_HERBALIST.id()));
    }
}
