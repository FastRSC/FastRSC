// Translated from fastrsc/content/plugins/authentic/npcs/shilo/Yanni.java by tools/content-tools (RustPort); not edited by hand.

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
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Yanni {
    me: Weak<Yanni>,
}
impl Yanni {
    pub fn new(cx: &Cx) -> Result<Rc<Yanni>> {
        Ok(Rc::new_cyclic(|me| Yanni { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Yanni> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Yanni {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::YANNI.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut count_items_interest: i32 = 0;
            if n.get_id(cx)? == NpcId::YANNI.id() {
                say(cx, Some(player), Some(n), &["Hello there!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Greetings Bwana!",
                        "My name is Yanni and I buy and sell antiques ",
                        "and other interesting items.",
                        "If you have any interesting items that you might",
                        "want to sell me, please let me see them and I'll",
                        "offer you a fair price.",
                        "Would you like me to have a look at your items",
                        "and give you a quote?",
                    ],
                )
                .await?;
                let menu: i32 = multi(cx, player, Some(n), &["Yes please!", "Maybe some other time?"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Great Bwana!"]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BONE_KEY.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["I'll give you 100 Gold for the Bone Key."]).await?;
                        count_items_interest += 1;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STONE_PLAQUE.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["I'll give you 100 Gold for the Stone-Plaque."]).await?;
                        count_items_interest += 1;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TATTERED_SCROLL.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["I'll give you 100 Gold for your tattered scroll"]).await?;
                        count_items_interest += 1;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CRUMPLED_SCROLL.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["I'll give you 100 Gold for your crumpled scroll"]).await?;
                        count_items_interest += 1;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::BERVIRIUS_TOMB_NOTES.id(),
                        Some(false),
                    )? {
                        npcsay(cx, Some(player), Some(n), &["I'll give you 100 Gold for your Bervirius Tomb Notes."])
                            .await?;
                        count_items_interest += 1;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCATING_CRYSTAL.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["WOW! I'll give you 500 Gold for your Locating Crystal!"])
                            .await?;
                        count_items_interest += 1;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BEADS_OF_THE_DEAD.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Great I'll give you 1000 Gold for your Beads of the Dead."],
                        )
                        .await?;
                        count_items_interest += 1;
                    }
                    if count_items_interest > 0 {
                        if count_items_interest > 1 {
                            npcsay(cx, Some(player), Some(n), &["Those are the items I am interested in Bwana."])
                                .await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["And that's the only item I am interested in."])
                                .await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["If you want to sell me those items, simply show them to me."],
                        )
                        .await?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Sorry Bwana, you have nothing I am interested in."])
                            .await?;
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Sure thing.", "Have a nice day Bwana."]).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for Yanni {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::YANNI.id());
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::YANNI.id() {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::BONE_KEY => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 100 Gold for it."]).await?;
                        // The bone key may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BONE_KEY.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 100)?;
                        player.message(cx, Some("You sell the Bone Key."))?;
                    }
                    ItemId::STONE_PLAQUE => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 100 Gold for it."]).await?;
                        // The stone plaque may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::STONE_PLAQUE.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 100)?;
                        player.message(cx, Some("You sell the Stone Plaque."))?;
                    }
                    ItemId::TATTERED_SCROLL => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 100 Gold for it."]).await?;
                        // The tattered scroll may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::TATTERED_SCROLL.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 100)?;
                        player.message(cx, Some("You sell the Tattered Scroll."))?;
                    }
                    ItemId::CRUMPLED_SCROLL => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 100 Gold for it."]).await?;
                        // The crumpled scroll may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::CRUMPLED_SCROLL.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 100)?;
                        player.message(cx, Some("You sell the crumpled Scroll."))?;
                    }
                    ItemId::BERVIRIUS_TOMB_NOTES => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 100 Gold for it."]).await?;
                        // The tomb notes may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BERVIRIUS_TOMB_NOTES.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 100)?;
                        player.message(cx, Some("You sell the Bervirius Tomb Notes."))?;
                    }
                    ItemId::LOCATING_CRYSTAL => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 500 Gold for it."]).await?;
                        // The locating crystal may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::LOCATING_CRYSTAL.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 500)?;
                        player.message(cx, Some("You sell the Locating Crystal."))?;
                    }
                    ItemId::BEADS_OF_THE_DEAD => {
                        npcsay(cx, Some(player), Some(npc), &["Great item, here's 1000 Gold for it."]).await?;
                        // The beads may be gone by the end of the line, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BEADS_OF_THE_DEAD.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::COINS.id(), 1000)?;
                        player.message(cx, Some("You sell Beads of the Dead."))?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
