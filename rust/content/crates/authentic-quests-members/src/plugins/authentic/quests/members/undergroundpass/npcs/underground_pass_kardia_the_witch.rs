// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassKardiaTheWitch {
    me: Weak<UndergroundPassKardiaTheWitch>,
}
impl UndergroundPassKardiaTheWitch {
    /// OBJECT IDs
    pub const WITCH_RAILING: i32 = 172;
    pub const WITCH_DOOR: i32 = 173;
    pub const WITCH_CHEST: i32 = 885;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassKardiaTheWitch>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassKardiaTheWitch { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassKardiaTheWitch> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpBoundTrigger for UndergroundPassKardiaTheWitch {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_RAILING)
            || (obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_DOOR));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_RAILING {
                mes(cx, &["inside you see Kardia the witch"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("her appearence make's you feel quite ill"))?;
            } else if obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_DOOR {
                if click == 0 {
                    if player.get_cache(cx)?.has_key(cx, Some("kardia_cat"))? {
                        player.message(cx, Some("you open the door"))?;
                        do_door(cx, obj, player)?;
                        mes(cx, &["and walk through"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("the witch is busy talking to the cat"))?;
                    } else {
                        let witch: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KARDIA_THE_WITCH.id(), 5)?;
                        player.message(cx, Some("you reach to open the door"))?;
                        if witch.is_some() {
                            npcsay(cx, Some(player), witch, &["get away...far away from here"]).await?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("the witch raises her hands above her"))?;
                            display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, true)?;
                            player
                                .damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?; // 6 lowest, 25 max.
                            npcsay(cx, Some(player), witch, &["haa haa.. die mortal"]).await?;
                        } else {
                            // TODO: find if something happens here authentically
                            player.message(cx, Some("but nothing seems to happen"))?;
                        }
                    }
                } else if click == 1 {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KARDIA_CAT.id(), Some(false))?
                        && (!player.get_cache(cx)?.has_key(cx, Some("kardia_cat"))?)
                    {
                        mes(cx, &["you place the cat by the door"])?;
                        delay(cx, 3).await?;
                        // The cat may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KARDIA_CAT.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        player.teleport(cx, 776, 3535)?;
                        mes(cx, &["you knock on the door and hide around the corner"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("the witch takes the cat inside"))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("kardia_cat"))? {
                            player.get_cache(cx)?.store(cx, Some("kardia_cat"), true)?;
                        }
                    } else if player.get_cache(cx)?.has_key(cx, Some("kardia_cat"))? {
                        mes(cx, &["there is no reply"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("inside you can hear the witch talking to her cat"))?;
                    } else {
                        mes(cx, &["you knock on the door"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("there is no reply"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for UndergroundPassKardiaTheWitch {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_CHEST);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_CHEST {
                mes(cx, &["you search the chest"])?;
                delay(cx, 3).await?;
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 6)
                    && (!player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))?)
                {
                    player.message(cx, Some("..inside you find a book a wooden doll.."))?;
                    player.message(cx, Some("...and two potions"))?;
                    give(cx, Some(player), ItemId::A_DOLL_OF_IBAN.id(), 1)?;
                    give(cx, Some(player), ItemId::OLD_JOURNAL.id(), 1)?;
                    give(cx, Some(player), ItemId::FULL_SUPER_ATTACK_POTION.id(), 1)?;
                    give(cx, Some(player), ItemId::FULL_STAT_RESTORATION_POTION.id(), 1)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))? {
                        player.get_cache(cx)?.store(cx, Some("doll_of_iban"), true)?;
                    }
                } else {
                    player.message(cx, Some("but you find nothing of interest"))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for UndergroundPassKardiaTheWitch {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok((i.get_id(cx)? == ItemId::KARDIA_CAT.id())
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KARDIA_CAT.id(), Some(false))?);
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (i.get_id(cx)? == ItemId::KARDIA_CAT.id())
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KARDIA_CAT.id(), Some(false))?
            {
                mes(cx, &["it's not very nice to squeeze one cat into a satchel"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("...two's just plain cruel!"))?;
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for UndergroundPassKardiaTheWitch {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_DOOR)
            && (item.get_catalog_id(cx)? == ItemId::KARDIA_CAT.id()));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == UndergroundPassKardiaTheWitch::WITCH_DOOR)
                && (item.get_catalog_id(cx)? == ItemId::KARDIA_CAT.id())
            {
                if !player.get_cache(cx)?.has_key(cx, Some("kardia_cat"))? {
                    mes(cx, &["you place the cat by the door"])?;
                    delay(cx, 3).await?;
                    // The cat may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KARDIA_CAT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.teleport(cx, 776, 3535)?;
                    mes(cx, &["you knock on the door and hide around the corner"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("the witch takes the cat inside"))?;
                    if !player.get_cache(cx)?.has_key(cx, Some("kardia_cat"))? {
                        player.get_cache(cx)?.store(cx, Some("kardia_cat"), true)?;
                    }
                } else {
                    mes(cx, &["the witch is busy playing..."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("with her other cat"))?;
                }
            }
            Ok(())
        })
    }
}
