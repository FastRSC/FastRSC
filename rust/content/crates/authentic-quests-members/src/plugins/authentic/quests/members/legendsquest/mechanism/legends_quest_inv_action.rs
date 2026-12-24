// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/mechanism/LegendsQuestInvAction.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc_i32_i32_i32_i32_player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestInvAction {
    me: Weak<LegendsQuestInvAction>,
}
impl LegendsQuestInvAction {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestInvAction>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestInvAction { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestInvAction> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for LegendsQuestInvAction {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::SCRIBBLED_NOTES.id()),
                Obj::from(ItemId::SCRAWLED_NOTES.id()),
                Obj::from(ItemId::SCATCHED_NOTES.id()),
                Obj::from(ItemId::ROUGH_SKETCH_OF_A_BOWL.id()),
                Obj::from(ItemId::SHAMANS_TOME.id()),
                Obj::from(ItemId::BOOKING_OF_BINDING.id()),
                Obj::from(ItemId::YOMMI_TREE_SEED.id()),
                Obj::from(ItemId::GERMINATED_YOMMI_TREE_SEED.id()),
                Obj::from(ItemId::A_RED_CRYSTAL.id()),
                Obj::from(ItemId::HOLY_FORCE_SPELL.id()),
                Obj::from(ItemId::GILDED_TOTEM_POLE.id()),
                Obj::from(ItemId::GUJUO_POTION.id()),
            ],
        )?);
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::GUJUO_POTION.id() {
                player.message(cx, Some("Are you sure you want to drink this?"))?;
                let drink: i32 =
                    multi_player_strs(cx, player, &["Yes, I'm sure...", "No, I've had second thoughts..."]).await?;
                if drink == 0 {
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GUJUO_POTION.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.message(cx, Some("You drink the potion..."))?;
                    give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        player.get_cache(cx)?.store(cx, Some("gujuo_potion"), true)?;
                    }
                    say(cx, Some(player), None, &["Mmmm....."]).await?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("It tastes sort of strange...like fried oranges..."))?;
                    say(cx, Some(player), None, &[".....!....."]).await?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("You feel somehow different..."))?;
                    delay(cx, 2).await?;
                    say(cx, Some(player), None, &["Let's just hope that this isn't a placibo!"]).await?;
                } else if drink == 1 {
                    player.message(cx, Some("You decide against drinking the potion..."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::GILDED_TOTEM_POLE.id() {
                mes(cx, &["This totem pole is utterly awe inspiring."])?;
                delay(cx, 2).await?;
                mes(cx, &["Perhaps you should show it to Radimus Erkle..."])?;
                delay(cx, 2).await?;
            } else if item.get_catalog_id(cx)? == ItemId::HOLY_FORCE_SPELL.id() {
                let n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ECHNED_ZEKIN.id(), 5)?;
                if n.is_some()
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 7)
                {
                    mes(cx, &["You thrust the Holy Force spell in front of the spirit."])?;
                    delay(cx, 3).await?;
                    mes_npc_strs(cx, n, &["A bright, holy light streams out from the paper spell."])?;
                    delay(cx, 2).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("already_cast_holy_spell"))? {
                        npcsay(cx, Some(player), n, &["Argghhhhh...not again....!"]).await?;
                    } else {
                        npcsay(cx, Some(player), n, &["Argghhhhh...noooooo!"]).await?;
                        player.get_cache(cx)?.store(cx, Some("already_cast_holy_spell"), true)?;
                    }
                    mes_npc_strs(cx, n, &["The spirit lets out an unearthly, blood curdling scream..."])?;
                    delay(cx, 2).await?;
                    let former_npc_x: i32 = nn(&n)?.get_x(cx)?;
                    let former_npc_y: i32 = nn(&n)?.get_y(cx)?;
                    if n.is_some() {
                        nn(&n)?.remove(cx)?;
                    }
                    let second_nezikchened: Option<Npc> = addnpc_i32_i32_i32_i32_player(
                        cx,
                        NpcId::NEZIKCHENED.id(),
                        former_npc_x,
                        former_npc_y,
                        TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                        player,
                    )?;
                    if second_nezikchened.is_some() {
                        mes_npc_strs(cx, second_nezikchened, &["The spell seems to weaken the Demon."])?;
                        delay_none(cx).await?;
                        nn(&second_nezikchened)?.get_skills(cx)?.set_level(
                            cx,
                            skill::defense(cx)?.id(cx)?,
                            nn(&second_nezikchened)?.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)? - 5,
                        )?;
                        if player.get_cache(cx)?.has_key(cx, Some("ran_from_2nd_nezi"))? {
                            nn(&second_nezikchened)?.get_update_flags(cx)?.set_chat_message(
                                cx,
                                Some(ChatMessage::new(
                                    cx,
                                    second_nezikchened.map(Into::into),
                                    "So you have returned and I am prepared for you now!",
                                    Some(player.into()),
                                )?),
                            )?;
                        } else {
                            nn(&second_nezikchened)?.get_update_flags(cx)?.set_chat_message(
                                cx,
                                Some(ChatMessage::new(
                                    cx,
                                    second_nezikchened.map(Into::into),
                                    "Now I am revealed to you Vacu, so shall ye perish.",
                                    Some(player.into()),
                                )?),
                            )?;
                        }
                        nn(&second_nezikchened)?.start_combat(cx, Some(player.into()))?;
                        let new_pray: i32 = ((player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? as f64)
                            / 2.0)
                            .ceil() as i32;
                        if (player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? - new_pray) < 30 {
                            mes(cx, &["A sense of fear comes over you "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You feel a sense of loss..."])?;
                            delay(cx, 2).await?;
                        } else {
                            mes(cx, &["An intense sense of fear comes over you "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You feel a great sense of loss..."])?;
                            delay(cx, 2).await?;
                        }
                        player.get_skills(cx)?.set_level(cx, skill::prayer(cx)?.id(cx)?, new_pray)?;
                        if player.get_cache(cx)?.has_key(cx, Some("ran_from_2nd_nezi"))? {
                            delay(cx, 11).await?;
                            mes(cx, &["The Demon takes out a dark dagger and throws it at you..."])?;
                            delay(cx, 2).await?;
                            if data_conversions::random(cx, 0, 1)? == 1 {
                                mes(cx, &["The dagger hits you with an agonising blow..."])?;
                                delay(cx, 2).await?;
                                player.damage(cx, 14)?;
                            } else {
                                mes(cx, &["But you neatly manage to dodge the attack."])?;
                                delay_none(cx).await?;
                            }
                        }
                    }
                } else {
                    mes(cx, &["There is no suitable candidate to cast this spell on."])?;
                    delay_none(cx).await?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::A_RED_CRYSTAL.id()) && (!nn(&config(cx)?)?.want_pets(cx)?) {
                mes(cx, &["As the crystal touches your hands a voice inside of your head says.."])?;
                delay(cx, 2).await?;
                mes(cx, &["@gre@Voice in head: Bring life to the dragons eye."])?;
                delay(cx, 2).await?;
            } else if item.get_catalog_id(cx)? == ItemId::GERMINATED_YOMMI_TREE_SEED.id() {
                mes(cx, &["These seeds have been germinated in pure water..."])?;
                delay(cx, 2).await?;
                player.message(cx, Some("They can be planted in fertile soil now..."))?;
            } else if item.get_catalog_id(cx)? == ItemId::YOMMI_TREE_SEED.id() {
                player.message(cx, Some("These seeds need to be germinated in pure water..."))?;
            } else if item.get_catalog_id(cx)? == ItemId::BOOKING_OF_BINDING.id() {
                player.message(cx, Some("You read the Book of Binding..."))?;
                let page: i32 =
                    multi_player_strs(cx, player, &["Arcana..", "Instructo...", "Defeati...", "Enchanto..."]).await?;
                if page == 0 {
                    mes(cx, &["You read the section entitled Arcana..."])?;
                    delay(cx, 2).await?;
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "Arcana...% % Use holy water to determine possesion, slight changes in appearance may be percieved when doused.% % Legendary Silverlight will help to defeat any demon by weakening it.% % Be wary of any demon, it may have special forms of attack. % % Use an Octagram shape to confine unearthly creatures of the underworld - the perfect geometry confuses them.",
                        true,
                    )?;
                } else if page == 1 {
                    mes(cx, &["You read the section entitled Instructo..."])?;
                    delay(cx, 2).await?;
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "Instructo...% % To make Holy water enchant small vials to contain the magic water.% % See later chapters for enchantment. Place sacred water into vial and equip as any other missile.",
                        true,
                    )?;
                } else if page == 2 {
                    mes(cx, &["You read the section entitled Defeati..."])?;
                    delay(cx, 2).await?;
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "Defeati...% %. Hold the book of binding open to the possesed letting the goodlight fall on them completely. Be prepared for as soon as the beast is released it will strike and strike hard.",
                        true,
                    )?;
                } else if page == 3 {
                    mes(cx, &["You read the section entitled Enchanto..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["This looks like an enchantment, it requires some magic and prayer to cast."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Would you like to try and cast this enchantment?"))?;
                    let opt: i32 =
                        multi_player_strs(cx, player, &["Yes, I'll try.", "No, I don't think I'll bother."]).await?;
                    //authentic, didn't matter option chosen
                    if (opt == 0) || (opt == 1) {
                        if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? < 10 {
                            player.message(cx, Some("You need at least ten prayer points to cast this spell."))?;
                            return Ok(());
                        }
                        if get_current_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? < 10 {
                            player.message(cx, Some("You need at least ten magic points to cast this spell."))?;
                            return Ok(());
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::EMPTY_VIAL.id(), Some(false))? {
                            mes(cx, &["The spell is cast perfectly.."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You enchant one of the empty vials."])?;
                            delay(cx, 3).await?;
                            // The vial may be gone by the end of the spell, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::EMPTY_VIAL.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::ENCHANTED_VIAL.id())?))?;
                        } else {
                            player.message(cx, Some("This spell looks as if it needs some other components."))?;
                        }
                    }
                }
            } else if in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::SCRIBBLED_NOTES.id()),
                    Obj::from(ItemId::SCRAWLED_NOTES.id()),
                    Obj::from(ItemId::SCATCHED_NOTES.id()),
                ],
            )? {
                player.message(cx, Some("You try your best to decode the writing, this is what you make out."))?;
                if item.get_catalog_id(cx)? == ItemId::SCRIBBLED_NOTES.id() {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "Daily notes of Ungadulu...% % Day 1...% % I have prepared the incantations and will invoke the spirits of my ancestors and pay them hommage. Though I feel a strange presence in these caves, it is with the heart of the lion that I fight my fears and mark the magical pentagram. % % Day 2... % % What have I done? My spirit is overthrown by a feeling of fear and evil, I am not myself these days and feel helpless and weak. % % From my teachings...                                                               ",
                        true,
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::SCRAWLED_NOTES.id() {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "I fear that the spirit of an ancient one resides within me and uses me...I am too weak to cast the curse myself and fight the beast within.% % Day 3....% %...my last hope is that someone will read this and aid me...I am undone and I fear....",
                        true,
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::SCATCHED_NOTES.id() {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "Day 4 ...% % These days come so fleetingly, I have no idea how long I have been here now...% % Day 5... % %A wizened charm will release me, but never magic that would would harm...",
                        true,
                    )?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::ROUGH_SKETCH_OF_A_BOWL.id() {
                mes(cx, &["You look at the rough sketch that Gujuo gave you."])?;
                delay(cx, 2).await?;
                player.message(cx, Some("It looks like a picture of a bowl..."))?;
            } else if item.get_catalog_id(cx)? == ItemId::SHAMANS_TOME.id() {
                mes(cx, &["You read the ancient shamans tome."])?;
                delay(cx, 2).await?;
                mes(cx, &["It is written in a strange sort of language but you manage a rough translation."])?;
                delay(cx, 6).await?;
                action_sender::send_box(
                    cx,
                    Some(player),
                    "% % ...scattered are my hopes that I will ever be released from this flaming Octagram, it is the only thing which will contain this beast within.% %Although it's grip over me is weakened with magic, it is hopeless to know if a saviour would guess this. % % I am doomed...",
                    true,
                )?;
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for LegendsQuestInvAction {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::YOMMI_TREE_SEED.id(),
            ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
        )?);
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
            if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::YOMMI_TREE_SEED.id(),
                ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
            )? {
                {
                    let mut i: i32 = 0;
                    while i < player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::YOMMI_TREE_SEED.id())?
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::YOMMI_TREE_SEED.id())?))?;
                        give(cx, Some(player), ItemId::GERMINATED_YOMMI_TREE_SEED.id(), 1)?;
                        i += 1;
                    }
                }
                player.message(cx, Some("You place the seeds in the pure sacred water..."))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                mes(cx, &["The pure water in the golden bowl has run out..."])?;
                delay(cx, 2).await?;
                player.message(cx, Some("You start to see little shoots growing on the seeds."))?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 4 {
                    player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 5)?;
                }
            }
            Ok(())
        })
    }
}
