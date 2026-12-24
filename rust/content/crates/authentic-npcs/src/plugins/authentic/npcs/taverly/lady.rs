// Translated from fastrsc/content/plugins/authentic/npcs/taverly/Lady.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Lady {
    me: Weak<Lady>,
}
impl Lady {
    pub fn new(cx: &Cx) -> Result<Rc<Lady>> {
        Ok(Rc::new_cyclic(|me| Lady { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Lady> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Lady {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "LadyGoodDayToYou")?)]).await?;
            let options: List<String> = List::new();
            options.add("Who are you?".to_string());
            options.add("Good day".to_string());
            if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL)? >= 3)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL)? == (-1)))
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::EXCALIBUR.id(), None)?)
            {
                options.add("I seek the sword Excalibur".to_string());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["I am the lady of the lake"]).await?;
            } else if option == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Aye, I have that artifact in my possesion",
                        "Tis very valuable and not an artifact to be given away lightly",
                        "I would want to give it away only to one who is worthy and good",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["And how am I meant to prove that"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I will set a test for you",
                        "First I need you to travel to Port Sarim",
                        "Then go to the upstairs room of the jeweller's shop there",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Ok that seems easy enough"]).await?;
                player.get_cache(cx)?.store(cx, Some("lady_test"), true)?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::LADY_LAKE.id());
    }
}
