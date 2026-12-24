// Translated from fastrsc/content/plugins/custom/minigames/mumsassistant/Mum.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_lumbridge_carol::ALumbridgeCarol;

pub struct Mum {
    me: Weak<Mum>,
}
impl Mum {
    pub fn new(cx: &Cx) -> Result<Rc<Mum>> {
        Ok(Rc::new_cyclic(|me| Mum { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Mum> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl MiniGameInterface for Mum {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::MUMS_ASSISTANT);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Mum's Assistant (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        player.get_cache(cx)?.set(cx, "mums_assistant", -1)?;
        Ok(())
    }
}
impl TalkNpcTrigger for Mum {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.a_lumbridge_carol(cx)? && ALumbridgeCarol::in_party_room(cx, npc)? {
                ALumbridgeCarol::party_dialogue(cx, player, npc).await?;
                return Ok(());
            }
            npcsay(cx, Some(player), Some(npc), &["Hello, sweetie", "I hope your adventuring is going well"]).await?;
            let mut stage: i32 = 0;
            if player.get_cache(cx)?.has_key(cx, Some("mums_assistant"))? {
                stage = player.get_cache(cx)?.get_int(cx, "mums_assistant")?;
            } else {
                stage = 0;
            }
            let options: List<String> = List::new();
            let sweater: String = "I've lost my Christmas sweater".to_string();
            let christmas: String = "Did you used to date the Duke?".to_string();
            let hello: String = "Hello mother, how are you today?".to_string();
            let what_ingredients: String = "What was I supposed to get you again?".to_string();
            let have_stuff: String = "I have the ingredients you needed".to_string();
            let pizza_bagel: String = "Could I please have another pizza bagel?".to_string();
            let bye: String = "Bye, have a good day".to_string();
            if nn(&config(cx)?)?.a_lumbridge_carol(cx)?
                && (ALumbridgeCarol::get_stage(cx, player)? == ALumbridgeCarol::LETTER_DELIVERY)
            {
                options.add(christmas.clone());
            }
            if (ALumbridgeCarol::get_stage(cx, player)? == ALumbridgeCarol::COMPLETED)
                && (!ALumbridgeCarol::has_sweater(cx, player)?)
            {
                options.add(sweater.clone());
            }
            if stage == 0 {
                // Not started
                options.add(hello.clone());
            } else if stage == 1 {
                // Started
                options.add(what_ingredients.clone());
                // Check for items
                if ((player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    ItemId::CHEESE.id(),
                    Some(false),
                )? > 0)
                    && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        ItemId::TOMATO.id(),
                        Some(false),
                    )? > 0))
                    && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        ItemId::PIZZA_BASE.id(),
                        Some(false),
                    )? > 0)
                {
                    options.add(have_stuff.clone());
                }
            } else if stage == (-1) {
                // Completed
                options.add(pizza_bagel.clone());
            }
            options.add(bye.clone());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(npc), &options.to_array_into(&final_options).to_vec()).await?;
            if option == (-1) {
                return Ok(());
            }
            if options.get(option)? == hello.as_str() {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Not very well, actually",
                        "I was going to make you a snack, but it seems I don't have the ingredients",
                        "And I have too much to do around the house to go out and get them",
                    ],
                )
                .await?;
                if multi(cx, player, Some(npc), &["I could get them for you", "That's okay, don't worry about it"])
                    .await?
                    == 0
                {
                    npcsay(cx, Some(player), Some(npc), &["Oh would you?", "That would be wonderful"]).await?;
                    say(cx, Some(player), Some(npc), &["What do you need?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "All I need is a tomato, a wedge of cheese, and some pizza dough",
                            "If you need help, I'm sure you could ask some of your little friends where to find things",
                        ],
                    )
                    .await?;
                    if multi(cx, player, Some(npc), &["Okay, I'll be right back", "Actually, maybe later"]).await? == 0
                    {
                        // Start
                        player.get_cache(cx)?.set(cx, "mums_assistant", 1)?;
                    }
                }
            } else if options.get(option)? == what_ingredients.as_str() {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Hehe, you can be so forgetful sometimes",
                        "All I need is a tomato, a wedge of cheese, and some pizza dough",
                        "Thanks again, dear!",
                    ],
                )
                .await?;
            } else if options.get(option)? == have_stuff.as_str() {
                // Get items
                let cheese: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        ItemId::CHEESE.id(),
                        Some(false),
                    )?,
                )?;
                let tomato: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        ItemId::TOMATO.id(),
                        Some(false),
                    )?,
                )?;
                let pizza_dough: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        ItemId::PIZZA_BASE.id(),
                        Some(false),
                    )?,
                )?;
                if (cheese.is_none() || tomato.is_none()) || pizza_dough.is_none() {
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(npc), &["Oh sweetie, thank you so much"]).await?;
                // Remove items
                mes(cx, &["You hand your mum the wedge of cheese"])?;
                delay(cx, 3).await?;
                // An ingredient may be gone by its turn, and those handed over come back, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, cheese)? == ((-1) as i64) {
                    return Ok(());
                }
                mes(cx, &["You hand your mum the tomato"])?;
                delay(cx, 3).await?;
                // An ingredient may be gone by its turn, and those handed over come back, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, tomato)? == ((-1) as i64) {
                    give(cx, Some(player), ItemId::CHEESE.id(), 1)?;
                    return Ok(());
                }
                mes(cx, &["You hand your mum the pizza dough"])?;
                delay(cx, 3).await?;
                // An ingredient may be gone by its turn, and those handed over come back, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, pizza_dough)? == ((-1) as i64) {
                    give(cx, Some(player), ItemId::CHEESE.id(), 1)?;
                    give(cx, Some(player), ItemId::TOMATO.id(), 1)?;
                    return Ok(());
                }
                mes(cx, &["She takes the ingredients and quickly whips up a plate of pizza bagels"])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), Some(npc), &["Here you are dear"]).await?;
                mes(cx, &["Your mother hands you a pizza bagel"])?;
                delay(cx, 3).await?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::PIZZA_BAGEL.id())?))?;
                say(cx, Some(player), Some(npc), &["Thank you"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["You can come back whenever you'd like another", "Thanks again!"],
                )
                .await?;
                player.send_mini_game_complete(cx, self.get_mini_game_id(cx)?, None)?;
            } else if options.get(option)? == pizza_bagel.as_str() {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Of course dear",
                        "But make sure you go out and get some exercise",
                        "We wouldn't want you to get fat",
                    ],
                )
                .await?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::PIZZA_BAGEL.id())?))?;
                mes(cx, &["Your mum hands you a pizza bagel"])?;
                delay(cx, 3).await?;
                say(cx, Some(player), Some(npc), &["Thank you"]).await?;
            } else if options.get(option)? == christmas.as_str() {
                ALumbridgeCarol::mum_dialogue(cx, player, npc).await?;
            } else if options.get(option)? == sweater.as_str() {
                npcsay(cx, Some(player), Some(npc), &["Oh dear", "That's ok", "Luckily I've made you a spare"]).await?;
                mes(cx, &["Your mum hands you a new Christmas sweater"])?;
                if player.is_male(cx)? {
                    give(cx, Some(player), ItemId::RED_CHRISTMAS_SWEATER.id(), 1)?;
                } else {
                    give(cx, Some(player), ItemId::FEMALE_RED_CHRISTMAS_SWEATER.id(), 1)?;
                }
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Don't forget that the material can be dyed very easily", "Stay warm!"],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::MUM.id());
    }
}
