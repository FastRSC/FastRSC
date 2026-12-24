// Translated from fastrsc/content/plugins/authentic/quests/members/watchtower/WatchTowerMechanism.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_chest;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WatchTowerMechanism {
    me: Weak<WatchTowerMechanism>,
}
impl WatchTowerMechanism {
    pub const TOBAN_CHEST_OPEN: i32 = 979;
    pub const TOBAN_CHEST_CLOSED: i32 = 978;
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerMechanism>> {
        Ok(Rc::new_cyclic(|me| WatchTowerMechanism { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerMechanism> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn has_all_crystals(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(((player.get_carried_items(cx)?.has_catalog_id(
            cx,
            ItemId::POWERING_CRYSTAL1.id(),
            Some(false),
        )? && player.get_carried_items(cx)?.has_catalog_id(
            cx,
            ItemId::POWERING_CRYSTAL2.id(),
            Some(false),
        )?) && player.get_carried_items(cx)?.has_catalog_id(
            cx,
            ItemId::POWERING_CRYSTAL3.id(),
            Some(false),
        )?) && player.get_carried_items(cx)?.has_catalog_id(
            cx,
            ItemId::POWERING_CRYSTAL4.id(),
            Some(false),
        )?);
    }
    pub async fn last_crystal_chat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["This is the last one"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Magnificent!",
                "At last you've brought all the crystals",
                "Now the shield generator can be activated again",
                "And once again Yanille will be safe",
                "From the threat of the ogres",
                "Throw the lever to activate the system...",
            ],
        )
        .await?;
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 9 {
            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER, 10)?;
        }
        Ok(())
    }
    pub async fn relic_parts(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if (player.get_cache(cx)?.has_key(cx, Some("wizard_relic_part_1"))?
            && player.get_cache(cx)?.has_key(cx, Some("wizard_relic_part_2"))?)
            && player.get_cache(cx)?.has_key(cx, Some("wizard_relic_part_3"))?
        {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Excellent! that seems to be all the pieces",
                    "Now I can assemble it...",
                    "Hmm, yes it is as I thought...",
                    "A statue symbolising an ogre warrior of old",
                    "Well, if you ever wanted to make friends with an ogre",
                    "Then this is the item to have!",
                ],
            )
            .await?;
            player.message(cx, Some("The wizard gives you a complete statue"))?;
            give(cx, Some(player), ItemId::OGRE_RELIC.id(), 1)?;
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 2 {
                player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER, 3)?;
            }
        } else {
            npcsay(cx, Some(player), Some(n), &["There may be more parts to find...", "I'll keep this for later"])
                .await?;
        }
        Ok(())
    }
}
impl TakeObjTrigger for WatchTowerMechanism {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(i.get_id(cx)?),
            &[
                Obj::from(ItemId::SHAMAN_ROBE.id()),
                Obj::from(ItemId::POWERING_CRYSTAL1.id()),
                Obj::from(ItemId::POWERING_CRYSTAL2.id()),
                Obj::from(ItemId::POWERING_CRYSTAL3.id()),
                Obj::from(ItemId::POWERING_CRYSTAL4.id()),
            ],
        )?);
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::SHAMAN_ROBE.id() {
                player.message(cx, Some("You take the robe"))?;
                give(cx, Some(player), ItemId::SHAMAN_ROBE.id(), 1)?;
                i.remove(cx)?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 5 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER, 6)?;
                }
            } else if (((i.get_id(cx)? == ItemId::POWERING_CRYSTAL1.id())
                || (i.get_id(cx)? == ItemId::POWERING_CRYSTAL2.id()))
                || (i.get_id(cx)? == ItemId::POWERING_CRYSTAL3.id()))
                || (i.get_id(cx)? == ItemId::POWERING_CRYSTAL4.id())
            {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1))
                    || nn(&i.get_location(cx)?)?.is_in_watchtower_pedestal(cx)?
                {
                    mes(cx, &["You try and take the crystal but its stuck solid!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You feel magic power coursing through the crystal..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The force renews your magic level"])?;
                    delay(cx, 3).await?;
                    let max_magic: i32 = get_max_level(cx, Some(player), skill::magic(cx)?.id(cx)?)?;
                    let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                    if get_current_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? < max_magic {
                        player.get_skills(cx)?.set_level_i32_i32_bool(
                            cx,
                            skill::magic(cx)?.id(cx)?,
                            max_magic,
                            send_update,
                        )?;
                        if !send_update {
                            player.get_skills(cx)?.send_update_all(cx)?;
                        }
                    }
                } else {
                    player.message(cx, Some("You take the crystal"))?;
                    give(cx, Some(player), i.get_id(cx)?, 1)?;
                    i.remove(cx)?;
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for WatchTowerMechanism {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(((((item1.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BODY.id())
            || (item1.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BASE.id()))
            || (item1.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_HEAD.id()))
            && (((item2.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BODY.id())
                || (item2.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BASE.id()))
                || (item2.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_HEAD.id())))
            || compare_items_ids(cx, item1, item2, ItemId::BAT_BONES.id(), ItemId::VIAL.id())?);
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
            if (((item1.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BODY.id())
                || (item1.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BASE.id()))
                || (item1.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_HEAD.id()))
                && (((item2.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BODY.id())
                    || (item2.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_BASE.id()))
                    || (item2.get_catalog_id(cx)? == ItemId::OGRE_RELIC_PART_HEAD.id()))
            {
                player.message(cx, Some("I think these fit together, but I can't seem to make it fit"))?;
                player.message(cx, Some("I am going to need someone with more experience to help me with this"))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::BAT_BONES.id(), ItemId::VIAL.id())? {
                player.message(cx, Some("The bat bones are to bulky to fit in the vial"))?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for WatchTowerMechanism {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == WatchTowerMechanism::TOBAN_CHEST_CLOSED)
            && (item.get_catalog_id(cx)? == ItemId::KEY.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == WatchTowerMechanism::TOBAN_CHEST_CLOSED)
                && (item.get_catalog_id(cx)? == ItemId::KEY.id())
            {
                open_chest(cx, Some(obj), 2000, WatchTowerMechanism::TOBAN_CHEST_OPEN)?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STOLEN_GOLD.id(), None)? {
                    mes(cx, &["You have already got the stolen gold"])?;
                    delay(cx, 3).await?;
                } else {
                    player.message(cx, Some("You find a stash of gold inside"))?;
                    mes(cx, &["You take the gold"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::STOLEN_GOLD.id(), 1)?;
                }
                player.message(cx, Some("The chest springs shut"))?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for WatchTowerMechanism {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((((npc.get_id(cx)? == NpcId::WATCHTOWER_WIZARD.id())
            && (item.get_catalog_id(cx)? != ItemId::FINGERNAILS.id()))
            || ((npc.get_id(cx)? == NpcId::CITY_GUARD.id())
                && (item.get_catalog_id(cx)? == ItemId::DEATH_RUNE.id())))
            || ((npc.get_id(cx)? == NpcId::OGRE_GUARD_CAVE_ENTRANCE.id())
                && (item.get_catalog_id(cx)? == ItemId::NIGHTSHADE.id())));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::WATCHTOWER_WIZARD.id() {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::POWERING_CRYSTAL1 => {
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 10)
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["More crystals ?", "I don't need any more now..."])
                                .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(npc), &["Wizard, look what I have found"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Well done! well done!",
                                "That's a crystal found!",
                                "You are clever",
                                "Hold onto it until you have all four...",
                            ],
                        )
                        .await?;
                        if self.has_all_crystals(cx, player)? {
                            self.last_crystal_chat(cx, player, npc).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Keep searching for the others",
                                    "If you've dropped any...",
                                    "Then you will need to go back to where you got it from",
                                ],
                            )
                            .await?;
                        }
                    }
                    ItemId::POWERING_CRYSTAL2 => {
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 10)
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["More crystals ?", "I don't need any more now..."])
                                .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(npc), &["Wizard, I have another crystal"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Superb!", "Keep up the good work", "Hold onto it until you have all four..."],
                        )
                        .await?;
                        if self.has_all_crystals(cx, player)? {
                            self.last_crystal_chat(cx, player, npc).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Keep searching for the others",
                                    "If you've dropped any...",
                                    "Then you will need to go back to where you got it from",
                                ],
                            )
                            .await?;
                        }
                    }
                    ItemId::POWERING_CRYSTAL3 => {
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 10)
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["More crystals ?", "I don't need any more now..."])
                                .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(npc), &["Wizard, here is another crystal"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I must say i'm impressed",
                                "May Saradomin speed you in finding them all",
                                "Hold onto it until you have all four...",
                            ],
                        )
                        .await?;
                        if self.has_all_crystals(cx, player)? {
                            self.last_crystal_chat(cx, player, npc).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Keep searching for the others",
                                    "If you've dropped any...",
                                    "Then you will need to go back to where you got it from",
                                ],
                            )
                            .await?;
                        }
                    }
                    ItemId::POWERING_CRYSTAL4 => {
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 10)
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["More crystals ?", "I don't need any more now..."])
                                .await?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(npc), &["Well done! Well done!"]).await?;
                        if self.has_all_crystals(cx, player)? {
                            self.last_crystal_chat(cx, player, npc).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Keep searching for the others",
                                    "If you've dropped any...",
                                    "Then you will need to go back to where you got it from",
                                ],
                            )
                            .await?;
                            // authentic only first time showing him without the other crystals triggered new dialogue
                            // on talk
                            if !player.get_cache(cx)?.has_key(cx, Some("crystal_rock"))? {
                                player.get_cache(cx)?.store(cx, Some("crystal_rock"), true)?;
                            }
                        }
                    }
                    ItemId::OGRE_RELIC_PART_BODY => {
                        say(cx, Some(player), Some(npc), &["I had this given to me"]).await?;
                        if (player.get_cache(cx)?.has_key(cx, Some("wizard_relic_part_1"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == 10))
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["I already have that part..."]).await?;
                        } else {
                            // The relic part may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::OGRE_RELIC_PART_BODY.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(cx, Some(player), Some(npc), &["It's part of an ogre relic"]).await?;
                            player.get_cache(cx)?.store(cx, Some("wizard_relic_part_1"), true)?;
                            self.relic_parts(cx, player, npc).await?;
                        }
                    }
                    ItemId::OGRE_RELIC_PART_BASE => {
                        say(cx, Some(player), Some(npc), &["I got given this by an ogre"]).await?;
                        if (player.get_cache(cx)?.has_key(cx, Some("wizard_relic_part_2"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == 10))
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["I already have that part..."]).await?;
                        } else {
                            // The relic part may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::OGRE_RELIC_PART_BASE.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(cx, Some(player), Some(npc), &["Good good,a part of an ogre relic"]).await?;
                            player.get_cache(cx)?.store(cx, Some("wizard_relic_part_2"), true)?;
                            self.relic_parts(cx, player, npc).await?;
                        }
                    }
                    ItemId::OGRE_RELIC_PART_HEAD => {
                        say(cx, Some(player), Some(npc), &["An ogre gave me this"]).await?;
                        if (player.get_cache(cx)?.has_key(cx, Some("wizard_relic_part_3"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == 10))
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(npc), &["I already have that part..."]).await?;
                        } else {
                            // The relic part may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::OGRE_RELIC_PART_HEAD.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(cx, Some(player), Some(npc), &["Ah, it's part of an old ogre statue"]).await?;
                            player.get_cache(cx)?.store(cx, Some("wizard_relic_part_3"), true)?;
                            self.relic_parts(cx, player, npc).await?;
                        }
                    }
                    ItemId::OGRE_RELIC => {
                        say(cx, Some(player), Some(npc), &["What is this ?"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["It is the ogre statue I finished for you..."]).await?;
                    }
                    ItemId::VIAL => {
                        npcsay(cx, Some(player), Some(npc), &["Oh lovely, fresh water...thanks!"]).await?;
                        // The vial may be gone by the end of the wizard's line, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::VIAL.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::EMPTY_VIAL.id())?))?;
                    }
                    ItemId::SKAVID_MAP => {
                        player.message(cx, Some("You give the map to the wizard"))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Well well! a map!",
                                "Indeed this shows the paths into the skavid caves",
                                "I suggest you search these now...",
                            ],
                        )
                        .await?;
                    }
                    ItemId::UNFINISHED_OGRE_POTION => {
                        npcsay(cx, Some(player), Some(npc), &["No no, the potion is not complete yet..."]).await?;
                    }
                    ItemId::OGRE_POTION => {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1)
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Another potion ?",
                                    "Ooo no, I don't think so...",
                                    "I can't let you use this anymore, it is just too dangerous",
                                    "I'd better take it from you before you injure yourself",
                                ],
                            )
                            .await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::OGRE_POTION.id())?))?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(npc), &["Yes I have made the potion"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["That's great news, let me infuse it with magic..."])
                            .await?;
                        player.message(cx, Some("The wizard mutters strange words over the liquid"))?;
                        // The potion may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::OGRE_POTION.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::MAGIC_OGRE_POTION.id(), 1)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Here it is, a dangerous substance",
                                "I must remind you that this potion can only be used",
                                "If your magic ability is high enough",
                            ],
                        )
                        .await?;
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 7 {
                            player.update_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::WATCHTOWER,
                                8,
                            )?;
                        }
                    }
                    ItemId::MAGIC_OGRE_POTION => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Yes that is the potion I enchanted for you", "Go and use it now..."],
                        )
                        .await?;
                    }
                    ItemId::ARMOUR
                    | ItemId::WATCH_TOWER_EYE_PATCH
                    | ItemId::ROBE
                    | ItemId::DAGGER
                    | ItemId::GOBLIN_ARMOUR
                    | ItemId::EYE_PATCH
                    | ItemId::IRON_DAGGER
                    | ItemId::WIZARDS_ROBE => {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? != 1 {
                            player.message(cx, Some("The wizard has no need for more evidence"))?;
                            return Ok(());
                        }
                        if item.get_catalog_id(cx)? == ItemId::EYE_PATCH.id() {
                            say(cx, Some(player), Some(npc), &["I found this eye patch"]).await?;
                        } else if item.get_catalog_id(cx)? == ItemId::GOBLIN_ARMOUR.id() {
                            say(cx, Some(player), Some(npc), &["Have a look at this goblin armour"]).await?;
                        } else if item.get_catalog_id(cx)? == ItemId::IRON_DAGGER.id() {
                            say(cx, Some(player), Some(npc), &["I found a dagger"]).await?;
                        } else if item.get_catalog_id(cx)? == ItemId::WIZARDS_ROBE.id() {
                            say(cx, Some(player), Some(npc), &["I have this robe"]).await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Let me see...",
                                "No, sorry this is not evidence",
                                "You need to keep searching im afraid",
                            ],
                        )
                        .await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if (npc.get_id(cx)? == NpcId::CITY_GUARD.id())
                && (item.get_catalog_id(cx)? == ItemId::DEATH_RUNE.id())
            {
                if (player.get_cache(cx)?.has_key(cx, Some("city_guard_riddle"))?
                    && player.get_cache(cx)?.get_boolean(cx, Some("city_guard_riddle"))?)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1))
                {
                    player.message(cx, Some("The guard is not listening to you"))?;
                } else {
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DEATH_RUNE.id())?))?;
                    give(cx, Some(player), ItemId::SKAVID_MAP.id(), 1)?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 3 {
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER, 4)?;
                    }
                    // player solved the riddle
                    player.get_cache(cx)?.store(cx, Some("city_guard_riddle"), true)?;
                    say(cx, Some(player), Some(npc), &["I worked it out!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Well well.. the imp has done it!", "Thanks for the rune", "This is what you be needing..."],
                    )
                    .await?;
                    player.message(cx, Some("The guard gives you a map"))?;
                }
            } else if (npc.get_id(cx)? == NpcId::OGRE_GUARD_CAVE_ENTRANCE.id())
                && (item.get_catalog_id(cx)? == ItemId::NIGHTSHADE.id())
            {
                if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? >= 0)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? < 5))
                    || ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1))
                        && (!nn(&config(cx)?)?.locked_post_quest_regions_accessible(cx)?))
                {
                    player.message(cx, Some("The guard is occupied at the moment"))?;
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some("You give the guard some nightshade"))?;
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::NIGHTSHADE.id())?))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["What is this!!!", "Arrrrgh! I cannot stand this plant!", "Ahhh, it burns! it burns!!!"],
                    )
                    .await?;
                    player.message(cx, Some("You run past the guard while he's busy..."))?;
                    player.teleport(cx, 647, 3644)?;
                }
            }
            Ok(())
        })
    }
}
