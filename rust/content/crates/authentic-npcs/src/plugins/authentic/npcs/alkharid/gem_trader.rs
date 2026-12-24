// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/GemTrader.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GemTrader {
    me: Weak<GemTrader>,
    pub shop: Field<Shop>,
}
impl GemTrader {
    pub fn new(cx: &Cx) -> Result<Rc<GemTrader>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            60000 * 10,
            100,
            70,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::UNCUT_SAPPHIRE.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::UNCUT_EMERALD.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::UNCUT_RUBY.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::UNCUT_DIAMOND.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::SAPPHIRE.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::EMERALD.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::RUBY.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::DIAMOND.id(), 0)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| GemTrader { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GemTrader> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for GemTrader {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for GemTrader {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for GemTrader {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GEM_TRADER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GEM_TRADER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(player.get_text(cx, "GemTraderGoodDayToYou")?),
                        Some("Would you be interested in buying some gems?".to_string()),
                    ],
                )
                .await?;
                let mut options: Arr<Option<String>>;
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? <= 2)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? >= 5)
                {
                    options = arr![Some("Yes please".to_string()), Some("No thankyou".to_string()),];
                } else {
                    options = arr![
                        Some("Yes please".to_string()),
                        Some("No thankyou".to_string()),
                        Some("I'm in search of a man named adam fitzharmon".to_string()),
                    ];
                }
                let option: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_vec()).await?;
                if option == 0 {
                    say(cx, Some(player), Some(n), &["Yes please"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["No thankyou"]).await?;
                } else if option == 2 {
                    say(cx, Some(player), Some(n), &["I'm in search of a man named Adam Fitzharmon"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Fitzharmon eh?",
                            "Thats the name of a Varrocian noble family if I'm not mistaken",
                            "I have seen a man of that persuasion about the place as of late",
                            "Wearing a poncey yellow cape",
                            "Came to my store, said he was after jewelry made from the perfect gold",
                            "Whatever that means",
                            "He's round about the desert still, looking for the perfect gold",
                            "He'll be somewhere where he might get some gold I'd wager",
                            "He might even be desperate enough to brave the scorpions",
                        ],
                    )
                    .await?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST, 4)?;
                }
            }
            Ok(())
        })
    }
}
