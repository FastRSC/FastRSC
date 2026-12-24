// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassSmearDollOfIban.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassSmearDollOfIban {
    me: Weak<UndergroundPassSmearDollOfIban>,
}
impl UndergroundPassSmearDollOfIban {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassSmearDollOfIban>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassSmearDollOfIban { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassSmearDollOfIban> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseInvTrigger for UndergroundPassSmearDollOfIban {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok((compare_items_ids(cx, item1, item2, ItemId::IBANS_ASHES.id(), ItemId::A_DOLL_OF_IBAN.id())?
            || compare_items_ids(cx, item1, item2, ItemId::IBANS_CONSCIENCE.id(), ItemId::A_DOLL_OF_IBAN.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::IBANS_SHADOW.id(), ItemId::A_DOLL_OF_IBAN.id())?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if compare_items_ids(cx, item1, item2, ItemId::IBANS_ASHES.id(), ItemId::A_DOLL_OF_IBAN.id())? {
                player.message(cx, Some("you rub the ashes into the doll"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::IBANS_ASHES.id())?))?;
                if (!player.get_cache(cx)?.has_key(cx, Some("ash_on_doll"))?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 6)
                {
                    player.get_cache(cx)?.store(cx, Some("ash_on_doll"), true)?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::IBANS_CONSCIENCE.id(), ItemId::A_DOLL_OF_IBAN.id())? {
                mes(cx, &["you crumble the doves skeleton into dust"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("and rub it into the doll"))?;
                // The conscience may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::IBANS_CONSCIENCE.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if (!player.get_cache(cx)?.has_key(cx, Some("cons_on_doll"))?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 6)
                {
                    player.get_cache(cx)?.store(cx, Some("cons_on_doll"), true)?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::IBANS_SHADOW.id(), ItemId::A_DOLL_OF_IBAN.id())? {
                mes(cx, &["you pour the strange liquid over the doll"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("it seeps into the cotton"))?;
                // The shadow may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::IBANS_SHADOW.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if (!player.get_cache(cx)?.has_key(cx, Some("shadow_on_doll"))?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 6)
                {
                    player.get_cache(cx)?.store(cx, Some("shadow_on_doll"), true)?;
                }
            }
            Ok(())
        })
    }
}
/*
 * A underground pass class for preparing the doll of iban.
 * Smearing (using items on the doll of iban) to finally complete it.
 **/
