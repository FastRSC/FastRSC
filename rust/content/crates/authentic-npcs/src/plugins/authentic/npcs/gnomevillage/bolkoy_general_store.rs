// Translated from fastrsc/content/plugins/authentic/npcs/gnomevillage/BolkoyGeneralStore.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct BolkoyGeneralStore {
    me: Weak<BolkoyGeneralStore>,
    pub shop: Field<Shop>,
}
impl BolkoyGeneralStore {
    pub fn new(cx: &Cx) -> Result<Rc<BolkoyGeneralStore>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            true,
            15000,
            130,
            40,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_PICKAXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::POT.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::JUG.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::SHEARS.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BUCKET.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CHISEL.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::HAMMER.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROWS.id(), 30)?,
                Item::new_i32_i32(cx, ItemId::COOKEDMEAT.id(), 2)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| BolkoyGeneralStore { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BolkoyGeneralStore> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn dialogue_shop(&self, cx: &Cx, player: Player, bolkoy: Npc) -> Result<()> {
        let options: i32 =
            multi_player_npc_bool_strs(cx, player, Some(bolkoy), false, &["What have you got?", "No thankyou"]).await?;
        //do not send over
        if options == 0 {
            say(cx, Some(player), Some(bolkoy), &["what have you got?"]).await?;
            npcsay(cx, Some(player), Some(bolkoy), &["take a look"]).await?;
            player.set_accessing_shop(cx, Some(self.shop.get()))?;
            action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
        } else if options == 1 {
            say(cx, Some(player), Some(bolkoy), &["no thankyou"]).await?;
            npcsay(cx, Some(player), Some(bolkoy), &["ok maybe later"]).await?;
        }
        Ok(())
    }
}
impl AbstractShop for BolkoyGeneralStore {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for BolkoyGeneralStore {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for BolkoyGeneralStore {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TREE_GNOME_VILLAGE)? {
                0 | 1 | 2 | 3 | 4 => {
                    say(cx, Some(player), Some(n), &["hello there"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "hello stranger, are you",
                            "new to these parts?",
                            "i'm bolkoy by the way",
                            "i'm the village shop keeper",
                            "would you like to buy something?",
                        ],
                    )
                    .await?;
                    self.dialogue_shop(cx, player, n).await?;
                }
                5 => {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "hello traveller",
                            "amazing, you recovered the orb",
                            "well i am impressed",
                            "would you like to buy something?",
                        ],
                    )
                    .await?;
                    self.dialogue_shop(cx, player, n).await?;
                }
                6 => {
                    if !player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))? {
                        say(cx, Some(player), Some(n), &["hi"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "oh, hello there",
                                "have you heard? they took",
                                "the other orbs, it's terrible",
                                "i suppose the show must go on",
                                "would you like to buy something?",
                            ],
                        )
                        .await?;
                    } else {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello there",
                                "you're that hero who saved the orbs",
                                "soon we will perform the ritual",
                                "and the village will be safe again",
                                "anyway, would you like anything from my shop?",
                            ],
                        )
                        .await?;
                    }
                    self.dialogue_shop(cx, player, n).await?;
                }
                -1 => {
                    say(cx, Some(player), Some(n), &["welcome, welcome"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "it's good to see you again",
                            "the village is much safer now",
                            "by the way i'm the village shop keeper",
                            "would you like to buy something?",
                        ],
                    )
                    .await?;
                    self.dialogue_shop(cx, player, n).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BOLKOY.id());
    }
}
