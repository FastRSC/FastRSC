// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/KebabSeller.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct KebabSeller {
    me: Weak<KebabSeller>,
}
impl KebabSeller {
    pub fn new(cx: &Cx) -> Result<Rc<KebabSeller>> {
        Ok(Rc::new_cyclic(|me| KebabSeller { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KebabSeller> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for KebabSeller {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut options: Arr<Option<String>>;
            npcsay(cx, Some(player), Some(n), &["Would you like to buy a nice kebab?", "Only 1 gold"]).await?;
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? <= 2)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? >= 5)
            {
                options = arr![Some("I think I'll give it a miss".to_string()), Some("Yes please".to_string()),];
            } else {
                options = arr![
                    Some("I think I'll give it a miss".to_string()),
                    Some("Yes please".to_string()),
                    Some("I'm in search of a man named adam fitzharmon".to_string()),
                ];
            }
            let option: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            if option == 0 {
                //nothing
            } else if option == 1 {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COINS.id())?))? != ((-1) as i64)
                {
                    player.message(cx, Some("You buy a kebab"))?;
                    give(cx, Some(player), ItemId::KEBAB.id(), 1)?;
                } else {
                    say(cx, Some(player), Some(n), &["Oops I forgot to bring any money with me"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Come back when you have some"]).await?;
                }
            } else if option == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I haven't seen him",
                        "I'm sure if he's been to Al Kharid recently",
                        "Someone around here will have seen him though",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KEBAB_SELLER.id());
    }
}
