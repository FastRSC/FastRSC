// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassDungeonFloor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::addloc_game_object;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delloc;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassDungeonFloor {
    me: Weak<UndergroundPassDungeonFloor>,
}
impl UndergroundPassDungeonFloor {
    /// OBJECT IDs
    pub const SPIDER_NEST_RAILING: i32 = 171;
    pub const LADDER: i32 = 920;
    pub const TOMB_OF_IBAN: i32 = 878;
    pub const DWARF_BARREL: i32 = 880;
    pub const PILE_OF_MUD: i32 = 890;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassDungeonFloor>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassDungeonFloor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassDungeonFloor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpBoundTrigger for UndergroundPassDungeonFloor {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == UndergroundPassDungeonFloor::SPIDER_NEST_RAILING);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassDungeonFloor::SPIDER_NEST_RAILING {
                mes(cx, &["you search the bars"])?;
                delay(cx, 3).await?;
                if (player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))?
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                        >= 7))
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                        == (-1))
                {
                    mes(cx, &["there's a gap big enough to squeeze through"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("would you like to try"))?;
                    let menu: i32 = multi_player_strs(cx, player, &["nope", "yes, lets do it"]).await?;
                    if menu == 1 {
                        player.message(cx, Some("you squeeze through the old railings"))?;
                        if obj.get_direction(cx)? == 0 {
                            if obj.get_y(cx)? == player.get_y(cx)? {
                                player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)? - 1)?;
                            } else {
                                player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
                            }
                        }
                    }
                } else {
                    player.message(cx, Some("but you can't quite squeeze through"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for UndergroundPassDungeonFloor {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == UndergroundPassDungeonFloor::LADDER)
            || (obj.get_id(cx)? == UndergroundPassDungeonFloor::TOMB_OF_IBAN))
            || (obj.get_id(cx)? == UndergroundPassDungeonFloor::DWARF_BARREL))
            || (obj.get_id(cx)? == UndergroundPassDungeonFloor::PILE_OF_MUD));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassDungeonFloor::LADDER {
                mes(cx, &["you climb the ladder"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("it leads to some stairs, you walk up..."))?;
                player.teleport(cx, 782, 3549)?;
            } else if obj.get_id(cx)? == UndergroundPassDungeonFloor::TOMB_OF_IBAN {
                mes(cx, &["you try to open the door of the tomb"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("but the door refuses to open"))?;
                mes(cx, &["you hear a noise from below"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("@red@leave me be"))?;
                let claws_of_iban: GameObject = GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    Some(point::location(cx, player.get_x(cx)?, player.get_y(cx)?)?),
                    879,
                    0,
                    0,
                )?;
                addloc_game_object(cx, Some(claws_of_iban))?;
                player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                say(cx, Some(player), None, &["aaarrgghhh"]).await?;
                delay(cx, 2).await?;
                delloc(cx, Some(claws_of_iban))?;
            } else if obj.get_id(cx)? == UndergroundPassDungeonFloor::DWARF_BARREL {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BUCKET.id(), Some(false))? {
                    player.message(cx, Some("you need a bucket first"))?;
                } else {
                    player.message(cx, Some("you poor some of the strong brew into your bucket"))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DWARF_BREW.id())?))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassDungeonFloor::PILE_OF_MUD {
                mes(cx, &["you climb the pile of mud"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("it leads to an old stair way"))?;
                player.teleport(cx, 773, 3417)?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for UndergroundPassDungeonFloor {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == UndergroundPassDungeonFloor::TOMB_OF_IBAN)
            && ((item.get_catalog_id(cx)? == ItemId::DWARF_BREW.id())
                || (item.get_catalog_id(cx)? == ItemId::TINDERBOX.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == UndergroundPassDungeonFloor::TOMB_OF_IBAN)
                && (item.get_catalog_id(cx)? == ItemId::DWARF_BREW.id())
            {
                if player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))?
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 6)
                {
                    player.message(cx, Some("you pour the strong alcohol over the tomb"))?;
                    if (!player.get_cache(cx)?.has_key(cx, Some("brew_on_tomb"))?)
                        && (!player.get_cache(cx)?.has_key(cx, Some("ash_on_doll"))?)
                    {
                        player.get_cache(cx)?.store(cx, Some("brew_on_tomb"), true)?;
                    }
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DWARF_BREW.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?;
                } else {
                    mes(cx, &["you consider pouring the brew over the grave"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("but it seems such a waste"))?;
                }
            } else if (obj.get_id(cx)? == UndergroundPassDungeonFloor::TOMB_OF_IBAN)
                && (item.get_catalog_id(cx)? == ItemId::TINDERBOX.id())
            {
                mes(cx, &["you try to set alight to the tomb"])?;
                delay(cx, 3).await?;
                if player.get_cache(cx)?.has_key(cx, Some("brew_on_tomb"))?
                    && (!player.get_cache(cx)?.has_key(cx, Some("ash_on_doll"))?)
                {
                    mes(cx, &["it bursts into flames"])?;
                    delay(cx, 3).await?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            97,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    addloc(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 10000)? as i32,
                    )?;
                    mes(cx, &["you search through the remains"])?;
                    delay(cx, 3).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::IBANS_ASHES.id(), Some(false))? {
                        player.message(cx, Some("and find the ashes of ibans corpse"))?;
                        addobject(cx, ItemId::IBANS_ASHES.id(), 1, 726, 654, player)?;
                    } else {
                        player.message(cx, Some("but find nothing"))?;
                    }
                    player.get_cache(cx)?.remove(cx, Some("brew_on_tomb"))?;
                } else {
                    player.message(cx, Some("but it will not light"))?;
                }
            }
            Ok(())
        })
    }
}
