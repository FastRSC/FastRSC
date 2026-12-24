// Translated from fastrsc/content/plugins/custom/misc/WoodcuttingGuild.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::validatebankpin;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WoodcuttingGuild {
    me: Weak<WoodcuttingGuild>,
}
impl WoodcuttingGuild {
    pub fn new(cx: &Cx) -> Result<Rc<WoodcuttingGuild>> {
        Ok(Rc::new_cyclic(|me| WoodcuttingGuild { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WoodcuttingGuild> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn front_gate(cx: &Cx, player: Player) -> Result<()> {
        if rune_script::ifnearvisnpc(cx, NpcId::FORESTER_WOODCUTTING_GUILD.id())? {
            WoodcuttingGuild::forester_dialogue(cx, player).await?;
        } else {
            rune_script::mes(cx, &["The gate is locked"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["The forester should be able to help you get in"])?;
        }
        Ok(())
    }
    pub async fn forester_dialogue(cx: &Cx, player: Player) -> Result<()> {
        rune_script::npcsay(cx, &["You need to pay a toll of 1000 gold before you can go in there"]).await?;
        let option: i32 =
            rune_script::multi(cx, &["Who does the money go to?", "Alright here you go", "No way"]).await?;
        if option == 0 {
            rune_script::npcsay(cx, &["This land is owned by Mr. McGrubor", "The money goes to him for its upkeep"])
                .await?;
        } else if option == 1 {
            if rune_script::ifheld(cx, ItemId::COINS.id(), 1000)? {
                rune_script::mes(cx, &["You hand the gold to the forester"])?;
                let item_to_remove: Item = Item::new_i32_i32(cx, ItemId::COINS.id(), 1000)?;
                if player.get_carried_items(cx)?.remove(cx, Some(item_to_remove))? == ((-1) as i64) {
                    return Ok(());
                }
                rune_script::delay(cx, 3).await?;
                if player.get_skills(cx)?.get_level(cx, skill::woodcutting(cx)?.id(cx)?)? >= 55 {
                    rune_script::mes(cx, &["The gate swings open and you walk through"])?;
                    player.teleport(cx, 560, 472)?;
                } else {
                    rune_script::mes(cx, &["The forester puts out his hand to stop you"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["Hold on a minute", "You aren't skilled enough to go in there"]).await?;
                    rune_script::say(cx, &["Well what about my gold?"]).await?;
                    rune_script::npcsay(cx, &["Consider it a donation"]).await?;
                    rune_script::mes(cx, &["You need to have a woodcutting level of 55 to enter"])?;
                }
            } else {
                rune_script::say(cx, &["Oh dear I don't seem to have enough money"]).await?;
                rune_script::npcsay(cx, &["Well then you aren't going in"]).await?;
            }
        }
        Ok(())
    }
    pub async fn open_bank(cx: &Cx, player: Player) -> Result<()> {
        if validatebankpin(cx, player, None).await? {
            player.set_accessing_bank(cx, true)?;
            action_sender::show_bank(cx, player)?;
        }
        Ok(())
    }
    pub fn take_from_bank(cx: &Cx, player: Player) -> Result<bool> {
        if nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::COINS.id())? >= 1000 {
            let _ = nn(&player.get_bank(cx)?)?.remove(cx, ItemId::COINS.id(), 1000, false)?;
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn mc_grubor_dialogue(cx: &Cx, player: Player) -> Result<()> {
        if nn(&player.get_attribute::<bool>(cx, "mcgrubor_bank", Some(false))?)? {
            if WoodcuttingGuild::take_from_bank(cx, player)? {
                rune_script::mes(cx, &["You open the bank chest and Mr. McGrubor takes his fee"])?;
                rune_script::delay(cx, 3).await?;
                WoodcuttingGuild::open_bank(cx, player).await?;
            } else {
                rune_script::mes(cx, &["You don't have enough coins in your bank!"])?;
                player.set_attribute(cx, "mcgrubor_bank", Obj::from(false))?;
            }
            return Ok(());
        }
        rune_script::npcsay(
            cx,
            &[
                "If you want to use my chest it'll cost you",
                "I've gotta pay my workers to take the stuff over to the bank",
                "Plus a small convenience fee on top of course",
            ],
        )
        .await?;
        let option: i32 = rune_script::multi_bool_strs(
            cx,
            false,
            &["Use bank chest - 1000 gold", "No thanks!", "Take fee from bank until logout"],
        )
        .await?;
        if option == 0 {
            rune_script::say(cx, &["Alright"]).await?;
            if rune_script::ifheld(cx, ItemId::COINS.id(), 1000)? {
                rune_script::mes(cx, &["You hand McGrubor the coins"])?;
                let item_to_remove: Item = Item::new_i32_i32(cx, ItemId::COINS.id(), 1000)?;
                if player.get_carried_items(cx)?.remove(cx, Some(item_to_remove))? == ((-1) as i64) {
                    return Ok(());
                }
                rune_script::delay(cx, 3).await?;
                rune_script::mes(cx, &["You open the bank chest"])?;
                rune_script::delay(cx, 3).await?;
                WoodcuttingGuild::open_bank(cx, player).await?;
            } else {
                rune_script::npcsay(
                    cx,
                    &["Looks like you don't have enough coins with you", "Best start walking to the bank then"],
                )
                .await?;
            }
        } else if option == 1 {
            rune_script::say(cx, &["No thanks!"]).await?;
        } else if option == 2 {
            rune_script::say(cx, &["I'm going to be here for a while", "You can just take the fee from my bank"])
                .await?;
            if WoodcuttingGuild::take_from_bank(cx, player)? {
                player.set_attribute(cx, "mcgrubor_bank", Obj::from(true))?;
                rune_script::mes(cx, &["You open the bank chest and Mr. McGrubor takes his fee"])?;
                rune_script::delay(cx, 3).await?;
                WoodcuttingGuild::open_bank(cx, player).await?;
            } else {
                rune_script::npcsay(cx, &["What are you talking about?", "You don't have enough gold in your bank"])
                    .await?;
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for WoodcuttingGuild {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::FORESTER_WOODCUTTING_GUILD.id() {
                let option: i32 = rune_script::multi(cx, &["Can I go in?", "What is this place?"]).await?;
                if option == 0 {
                    WoodcuttingGuild::forester_dialogue(cx, player).await?;
                } else if option == 1 {
                    rune_script::npcsay(
                        cx,
                        &["This is McGrubor's wood", "For a small fee you can go in and cut the trees"],
                    )
                    .await?;
                }
            } else if npc.get_id(cx)? == NpcId::MCGRUBOR.id() {
                let option: i32 =
                    rune_script::multi(cx, &["Can I use your bank chest?", "Your guard dogs keep attacking me"])
                        .await?;
                if option == 0 {
                    WoodcuttingGuild::mc_grubor_dialogue(cx, player).await?;
                } else if option == 1 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "They're just doing what I trained them to do",
                            "A dog isn't gonna know if you paid to be in here or not",
                            "If you don't like it you can leave",
                        ],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(
            (npc.get_id(cx)? == NpcId::FORESTER_WOODCUTTING_GUILD.id()) || (npc.get_id(cx)? == NpcId::MCGRUBOR.id())
        );
    }
}
