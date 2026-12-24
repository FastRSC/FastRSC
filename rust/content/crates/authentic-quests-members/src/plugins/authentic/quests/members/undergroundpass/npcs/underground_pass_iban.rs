// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassIban.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassIban {
    me: Weak<UndergroundPassIban>,
}
impl UndergroundPassIban {
    pub const PIT_OF_THE_DAMNED: i32 = 913;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassIban>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassIban { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassIban> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseLocTrigger for UndergroundPassIban {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == UndergroundPassIban::PIT_OF_THE_DAMNED)
            && (item.get_catalog_id(cx)? == ItemId::A_DOLL_OF_IBAN.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassIban::PIT_OF_THE_DAMNED {
                //iban has been killed (+ doesn't matter status of doll)
                if at_quest_stages(cx, player, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS, &[8, -1])?
                {
                    player.message(cx, Some("iban is already dead"))?;
                    return Ok(());
                }
                let mut defeated: bool = false;
                if ((player.get_cache(cx)?.has_key(cx, Some("poison_on_doll"))?
                    && player.get_cache(cx)?.has_key(cx, Some("cons_on_doll"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("ash_on_doll"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("shadow_on_doll"))?
                {
                    let iban: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::IBAN.id(), 10)?;
                    if iban.is_none() {
                        player.message(cx, Some("iban is still not here"))?;
                        return Ok(());
                    } else {
                        mes(cx, &["you throw the doll of iban into the pit"])?;
                        delay(cx, 3).await?;
                        // The doll may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::A_DOLL_OF_IBAN.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        defeated = true;
                        player.set_attribute(cx, "iban_bubble_show", Obj::from(true))?;
                        npcsay(
                            cx,
                            Some(player),
                            iban,
                            &[
                                "what's happening?, it's dark here...so dark",
                                "im falling into the dark, what have you done?",
                            ],
                        )
                        .await?;
                        mes(cx, &["iban falls to his knees clutching his throat"])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), iban, &["noooooooo!"]).await?;
                        player.message(cx, Some("iban slumps motionless to the floor"))?;
                        nn(&iban)?.remove(cx)?;
                    }
                    if defeated {
                        mes(cx, &["a roar comes from the pit of the damned"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the infamous iban has finally gone to rest"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("amongst ibans remains you find his staff.."))?;
                        mes(cx, &["...and some runes"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("suddenly around you rocks crash to the floor.."))?;
                        mes(cx, &["...as the ground begins to shake"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the temple walls begin to collapse in"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["and you're thrown from the temple platform"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::STAFF_OF_IBAN.id(), 1)?;
                        give(cx, Some(player), ItemId::DEATH_RUNE.id(), 15)?;
                        give(cx, Some(player), ItemId::FIRE_RUNE.id(), 30)?;
                        player.teleport(cx, 687, 3485)?;
                        /*player may teleport out after defeating iban
                         * without talking to koftik (very likely and logic)*/
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                            8,
                        )?;
                        //REMOVE CACHES
                        player.get_cache(cx)?.remove(cx, Some("orb_of_light1"))?;
                        player.get_cache(cx)?.remove(cx, Some("orb_of_light2"))?;
                        player.get_cache(cx)?.remove(cx, Some("orb_of_light3"))?;
                        player.get_cache(cx)?.remove(cx, Some("orb_of_light4"))?;
                        if player.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                            player.get_cache(cx)?.remove(cx, Some("stalagmite"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("crate_food"))? {
                            player.get_cache(cx)?.remove(cx, Some("crate_food"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("paladin_food"))? {
                            player.get_cache(cx)?.remove(cx, Some("paladin_food"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("brew_on_tomb"))? {
                            player.get_cache(cx)?.remove(cx, Some("brew_on_tomb"))?;
                        }
                        player.get_cache(cx)?.remove(cx, Some("rope_wall_grill"))?;
                        player.get_cache(cx)?.remove(cx, Some("flames_of_zamorak1"))?;
                        player.get_cache(cx)?.remove(cx, Some("flames_of_zamorak2"))?;
                        player.get_cache(cx)?.remove(cx, Some("flames_of_zamorak3"))?;
                        player.get_cache(cx)?.remove(cx, Some("doll_of_iban"))?;
                        player.get_cache(cx)?.remove(cx, Some("kardia_cat"))?;
                        player.get_cache(cx)?.remove(cx, Some("poison_on_doll"))?;
                        player.get_cache(cx)?.remove(cx, Some("cons_on_doll"))?;
                        player.get_cache(cx)?.remove(cx, Some("ash_on_doll"))?;
                        player.get_cache(cx)?.remove(cx, Some("shadow_on_doll"))?;
                        //reset flag on last map koftik npc
                        player.get_cache(cx)?.store(cx, Some("advised_koftik"), false)?;
                        /* end the show! */
                    }
                } else {
                    player.message(cx, Some("the doll is still incomplete"))?;
                }
            }
            Ok(())
        })
    }
}
