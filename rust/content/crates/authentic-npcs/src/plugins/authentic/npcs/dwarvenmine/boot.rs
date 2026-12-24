// Translated from fastrsc/content/plugins/authentic/npcs/dwarvenmine/Boot.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Boot {
    me: Weak<Boot>,
}
impl Boot {
    pub fn new(cx: &Cx) -> Result<Rc<Boot>> {
        Ok(Rc::new_cyclic(|me| Boot { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Boot> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Boot {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello tall person"]).await?;
            let options: List<String> = List::new();
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? == 5 {
                options.add("Hello I'm in search of very high quality gold".to_string());
            }
            options.add("Hello short person".to_string());
            options.add("Why are you called boot?".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? == 5 {
                if option == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmm well the best gold I know of",
                            "is east of the great city of Ardougne",
                            "In some certain rocks underground there",
                            "Its not the easiest of rocks to get to though I've heard",
                        ],
                    )
                    .await?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST, 6)?;
                } else if option == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Because when I was a very young dwarf", "I used to sleep in a large boot"],
                    )
                    .await?;
                }
            } else {
                if option == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Because when I was a very young dwarf", "I used to sleep in a large boot"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BOOT_THE_DWARF.id());
    }
}
