// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Apothecary.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifheld_player_i32;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;

pub struct Apothecary {
    me: Weak<Apothecary>,
    pub potion_ids: Field<Arr<i32>>,
}
impl Apothecary {
    pub fn new(cx: &Cx) -> Result<Rc<Apothecary>> {
        #[allow(unused_mut)]
        let mut this_potion_ids: Arr<i32> = arr![
            ItemId::FULL_ATTACK_POTION.id(),
            ItemId::TWO_ATTACK_POTION.id(),
            ItemId::ONE_ATTACK_POTION.id(),
            ItemId::FULL_CURE_POISON_POTION.id(),
            ItemId::TWO_CURE_POISON_POTION.id(),
            ItemId::ONE_CURE_POISON_POTION.id(),
            ItemId::FULL_STRENGTH_POTION.id(),
            ItemId::THREE_STRENGTH_POTION.id(),
            ItemId::TWO_STRENGTH_POTION.id(),
            ItemId::ONE_STRENGTH_POTION.id(),
            ItemId::FULL_STAT_RESTORATION_POTION.id(),
            ItemId::TWO_STAT_RESTORATION_POTION.id(),
            ItemId::ONE_STAT_RESTORATION_POTION.id(),
            ItemId::FULL_DEFENSE_POTION.id(),
            ItemId::TWO_DEFENSE_POTION.id(),
            ItemId::ONE_DEFENSE_POTION.id(),
            ItemId::FULL_RESTORE_PRAYER_POTION.id(),
            ItemId::TWO_RESTORE_PRAYER_POTION.id(),
            ItemId::ONE_RESTORE_PRAYER_POTION.id(),
            ItemId::FULL_SUPER_ATTACK_POTION.id(),
            ItemId::TWO_SUPER_ATTACK_POTION.id(),
            ItemId::ONE_SUPER_ATTACK_POTION.id(),
            ItemId::FULL_POISON_ANTIDOTE.id(),
            ItemId::TWO_POISON_ANTIDOTE.id(),
            ItemId::ONE_POISON_ANTIDOTE.id(),
            ItemId::FULL_FISHING_POTION.id(),
            ItemId::TWO_FISHING_POTION.id(),
            ItemId::ONE_FISHING_POTION.id(),
            ItemId::FULL_SUPER_STRENGTH_POTION.id(),
            ItemId::TWO_SUPER_STRENGTH_POTION.id(),
            ItemId::ONE_SUPER_STRENGTH_POTION.id(),
            ItemId::WEAPON_POISON.id(),
            ItemId::FULL_SUPER_DEFENSE_POTION.id(),
            ItemId::TWO_SUPER_DEFENSE_POTION.id(),
            ItemId::ONE_SUPER_DEFENSE_POTION.id(),
            ItemId::FULL_RANGING_POTION.id(),
            ItemId::TWO_RANGING_POTION.id(),
            ItemId::ONE_RANGING_POTION.id(),
            ItemId::FULL_POTION_OF_ZAMORAK.id(),
            ItemId::TWO_POTION_OF_ZAMORAK.id(),
            ItemId::ONE_POTION_OF_ZAMORAK.id(),
            ItemId::FULL_RUNECRAFT_POTION.id(),
            ItemId::TWO_RUNECRAFT_POTION.id(),
            ItemId::ONE_RUNECRAFT_POTION.id(),
            ItemId::FULL_SUPER_RUNECRAFT_POTION.id(),
            ItemId::TWO_SUPER_RUNECRAFT_POTION.id(),
            ItemId::ONE_SUPER_RUNECRAFT_POTION.id(),
            ItemId::FULL_MAGIC_POTION.id(),
            ItemId::TWO_MAGIC_POTION.id(),
            ItemId::ONE_MAGIC_POTION.id(),
            ItemId::FULL_POTION_OF_SARADOMIN.id(),
            ItemId::TWO_POTION_OF_SARADOMIN.id(),
            ItemId::ONE_POTION_OF_SARADOMIN.id(),
        ];
        Ok(Rc::new_cyclic(|me| Apothecary { me: me.clone(), potion_ids: Field::new(this_potion_ids) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Apothecary> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_potion(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? < 5 {
            player.message(cx, Some("You don't have enough coins"))?;
            return Ok(());
        }
        if (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::LIMPWURT_ROOT.id())? < 1)
            || (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::RED_SPIDERS_EGGS.id())? < 1)
        {
            player.message(cx, Some("You don't have all the ingredients"))?;
            return Ok(());
        }
        player.message(cx, Some("You give a limpwurt root some red spiders eggs and 5 coins to the apothecary"))?;
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIMPWURT_ROOT.id())?))?;
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RED_SPIDERS_EGGS.id())?))?;
        delay(cx, 3).await?;
        player.message(cx, Some("The Apothecary brews up a potion"))?;
        delay(cx, 4).await?;
        player.message(cx, Some("The Apothecary gives you a strength potion"))?;
        give(cx, Some(player), ItemId::FULL_STRENGTH_POTION.id(), 1)?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_potion(cx, player)).await?;
        }
        Ok(())
    }
    pub async fn empty_vials(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let cost_per_vial: i32 = 50;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                Some(format!("Yes, but I'll have to charge you {} gold per potion for proper disposal", cost_per_vial)),
                Some("And I can only dispose of completed potions".to_string()),
            ],
        )
        .await?;
        // Get all the potions the player is holding
        let mut vials: i32 = 0;
        for potion in self.potion_ids.get().to_vec() {
            // Counts both noted and unnoted
            vials += player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, potion, None)?;
        }
        if vials <= 0 {
            return Ok(());
        }
        let cost: i32 = vials * cost_per_vial;
        let held_gp: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[Some(format!("Since you're holding {} potions, that will cost {} gold", vials, cost))],
        )
        .await?;
        if held_gp >= cost {
            npcsay(cx, Some(player), Some(npc), &["Would you like me to empty your vials for you?"]).await?;
            if multi(cx, player, Some(npc), &["Yes please", "No thankyou"]).await? == 0 {
                for potion in self.potion_ids.get().to_vec() {
                    // Break out if the player has no more potions or gold.
                    if vials <= 0 {
                        break;
                    }
                    if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? <= 0 {
                        return Ok(());
                    }
                    // Remove both noted and unnoted versions of the potion
                    let noted_count: i32 =
                        player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, potion, Some(true))?;
                    let unnoted_count: i32 =
                        player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, potion, Some(false))?;
                    let total_removed: i32 = noted_count + unnoted_count;
                    // Break out if they don't have any of this potion
                    if total_removed == 0 {
                        continue;
                    }
                    // The gold may be short by the end of the menu, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::COINS.id(), total_removed * cost_per_vial)? {
                        return Ok(());
                    }
                    if noted_count > 0 {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32_bool(cx, potion, noted_count, true)?))?;
                    }
                    if unnoted_count > 0 {
                        for i in 0..unnoted_count {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32_bool(cx, potion, 1, false)?))?;
                        }
                    }
                    // Subtract form the total
                    vials -= total_removed;
                    // Subtract gp
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), total_removed * cost_per_vial)?))?;
                    // Give vials
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32_bool(cx, ItemId::EMPTY_VIAL.id(), total_removed, true)?))?;
                }
                mes(cx, &["You hand the potions and gold to the apothecary"])?;
                delay(cx, 3).await?;
                mes(cx, &["He takes the potions and empties the contents into a large container"])?;
                delay(cx, 3).await?;
                mes(cx, &["He hands you the newly-emptied vials"])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), Some(npc), &["There you are"]).await?;
            }
        } else {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "Unfortunately, it looks like you don't have enough gold to cover the costs",
                    "Feel free to come back when you have more gold or less potions",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn fill_with_water(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let cost_per_vial: i32 = 50;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[Some(format!("Yes, but I'll have to charge you {} gold per vial to cover my water bill", cost_per_vial))],
        )
        .await?;
        // Get all the vials the player is holding
        let noted_count: i32 =
            player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::EMPTY_VIAL.id(), Some(true))?;
        let unnoted_count: i32 =
            player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::EMPTY_VIAL.id(), Some(false))?;
        let total_vials: i32 = noted_count + unnoted_count;
        if total_vials <= 0 {
            return Ok(());
        }
        let cost: i32 = total_vials * cost_per_vial;
        let held_gp: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[Some(format!("Since you're holding {} vials, that will cost {} gold", total_vials, cost))],
        )
        .await?;
        if held_gp >= cost {
            npcsay(cx, Some(player), Some(npc), &["Would you like me to fill your vials for you?"]).await?;
            if multi(cx, player, Some(npc), &["Yes please", "No thank you"]).await? == 0 {
                // The vials or the gold may be short by the end of the menu, a deliberate deviation (design §2, U179).
                if ((player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    ItemId::EMPTY_VIAL.id(),
                    Some(true),
                )? < noted_count)
                    || (!ifheld(cx, player, ItemId::EMPTY_VIAL.id(), unnoted_count)?))
                    || (!ifheld(cx, player, ItemId::COINS.id(), total_vials * cost_per_vial)?)
                {
                    return Ok(());
                }
                // Remove both noted and unnoted versions of the vials
                if noted_count > 0 {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32_bool(cx, ItemId::EMPTY_VIAL.id(), noted_count, true)?))?;
                }
                if unnoted_count > 0 {
                    for i in 0..unnoted_count {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32_bool(cx, ItemId::EMPTY_VIAL.id(), 1, false)?))?;
                    }
                }
                // Subtract gp
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), total_vials * cost_per_vial)?))?;
                // Give vials
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new_i32_i32_bool(cx, ItemId::VIAL.id(), total_vials, true)?))?;
                // Let player know stuff happened
                mes(cx, &["You hand the vials and gold to the apothecary"])?;
                delay(cx, 3).await?;
                mes(cx, &["He takes the vials and fills them with water"])?;
                delay(cx, 3).await?;
                mes(cx, &["He hands you the newly-filled vials"])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), Some(npc), &["There you are"]).await?;
            }
        } else {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "Unfortunately, it looks like you don't have enough gold to cover the costs",
                    "Feel free to come back when you have more gold or less vials",
                ],
            )
            .await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Apothecary {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::ROMEO_N_JULIET)? == 4 {
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Apothecary. Father Lawrence sent me", "I need some Cadava potion to help Romeo and Juliet"],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Cadava potion. Its pretty nasty. And hard to make",
                        "Wing of Rat, Tail of frog. Ear of snake and horn of dog",
                        "I have all that, but I need some cadavaberries",
                        "You will have to find them while I get the rest ready",
                        "Bring them here when you have them. But be careful. They are nasty",
                    ],
                )
                .await?;
                player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::ROMEO_N_JULIET, 5)?;
                return Ok(());
            } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::ROMEO_N_JULIET)? == 5 {
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CADAVABERRIES.id())? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Keep searching for the berries", "They are needed for the potion"],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), Some(npc), &["Well done. You have the berries"]).await?;
                    mes(cx, &["You hand over the berries"])?;
                    delay(cx, 3).await?;
                    // The berries may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CADAVABERRIES.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.message(cx, Some("Which the apothecary shakes up in vial of strange liquid"))?;
                    npcsay(cx, Some(player), Some(npc), &["Here is what you need"]).await?;
                    player.message(cx, Some("The apothecary gives you a Cadava potion"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::CADAVA.id())?))?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::ROMEO_N_JULIET, 6)?;
                }
                return Ok(());
            }
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &["I am the apothecary", "I have potions to brew. Do you need anything specific?"],
            )
            .await?;
            /*if (!getServer().getConfig().WANT_EXPERIENCE_ELIXIRS)
                option = showMenu(p, n, "Can you make a strength potion?",
                    "Do you know a potion to make hair fall out?",
                    "Have you got any good potions to give way?");
            else
                option = showMenu(p, n, "Can you make a strength potion?",
                    "Do you know a potion to make hair fall out?",
                    "Have you got any good potions to give way?",
                    "Do you have any experience elixir?");*/
            // Disabled experience elixir due to not being functional at this time
            let options: List<String> = List::new();
            options.add("Can you make a strength potion?".to_string());
            options.add("Do you know a potion to make hair fall out?".to_string());
            options.add("Have you got any good potions to give way?".to_string());
            if (nn(&config(cx)?)?.a_bone_to_pick(cx)?
                && (ABoneToPick::get_stage(cx, player)? == ABoneToPick::TALKED_TO_ODDENSTEIN))
                && (!ifheld_player_i32(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id())?)
            {
                options.add("Can I have a pestle and mortar?".to_string());
            } else if nn(&config(cx)?)?.want_apothecary_qol(cx)? && (!player.get_qol_opt_out(cx)?) {
                options.add("Could you empty these vials?".to_string());
                options.add("Could you fill these vials with water?".to_string());
            }
            let option: i32 = multi(cx, player, Some(npc), &options.to_array().to_vec()).await?;
            if option == 0 {
                if (ifheld(cx, player, ItemId::COINS.id(), 5)?
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIMPWURT_ROOT.id(), Some(false))?)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RED_SPIDERS_EGGS.id(), Some(false))?
                {
                    say(cx, Some(player), Some(npc), &["I have the root and spiders eggs needed to make it"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Well give me them and 5 gold and I'll make you your potion"],
                    )
                    .await?;
                    let sub_option: i32 = multi(cx, player, Some(npc), &["Yes ok", "No thanks"]).await?;
                    if sub_option == 0 {
                        let cointimes: i32 =
                            player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? / 5;
                        let roottimes: i32 = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .count_id_i32(cx, ItemId::LIMPWURT_ROOT.id())?;
                        let eggtimes: i32 = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .count_id_i32(cx, ItemId::RED_SPIDERS_EGGS.id())?;
                        let mut repeat: i32 = cointimes.min(roottimes);
                        repeat = eggtimes.min(repeat);
                        if !player.get_config(cx)?.want_custom_sprites(cx)? {
                            repeat = 1;
                        }
                        startbatch(cx, repeat)?;
                        self.batch_potion(cx, player).await?;
                    }
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Yes. But the ingredients are a little hard to find",
                            "If you ever get them I will make it for you. For a cost",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["So what are the ingredients?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "You'll need to find to find the eggs of the deadly red spider",
                            "And a limpwurt root",
                            "Oh and you'll have to pay me 5 coins",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["Ok, I'll look out for them"]).await?;
                }
            } else if option == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["I do indeed. I gave it to my mother. That's why I now live alone"],
                )
                .await?;
            } else if option == 2 {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POTION.id(), Some(false))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Only that spot cream. Hope you enjoy it", "Yes, ok. Try this potion"],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::POTION.id(), 1)?;
                } else {
                    let chance: i32 = data_conversions::random(cx, 0, 2)?;
                    if chance < 2 {
                        npcsay(cx, Some(player), Some(npc), &["Yes, ok. Try this potion"]).await?;
                        give(cx, Some(player), ItemId::POTION.id(), 1)?;
                    } else {
                        npcsay(cx, Some(player), Some(npc), &["Sorry, charity is not my strong point"]).await?;
                    }
                }
            } else if (((option == 3) && nn(&config(cx)?)?.a_bone_to_pick(cx)?)
                && (ABoneToPick::get_stage(cx, player)? == ABoneToPick::TALKED_TO_ODDENSTEIN))
                && (!ifheld_player_i32(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id())?)
            {
                ABoneToPick::apothecary_dialogue(cx, player, npc).await?;
            } else if ((option == 3) && (!player.get_qol_opt_out(cx)?))
                && player.get_config(cx)?.want_custom_sprites(cx)?
            {
                // Empty vials
                self.empty_vials(cx, player, npc).await?;
            } else if ((option == 4) && (!player.get_qol_opt_out(cx)?))
                && player.get_config(cx)?.want_custom_sprites(cx)?
            {
                // Fill with water
                self.fill_with_water(cx, player, npc).await?;
            }
            Ok(())
            /* } else if (option == 3 && config().WANT_EXPERIENCE_ELIXIRS) {
                npcsay(player, n, "Yes, it's my most mysterious and special elixir",
                    "It has a strange taste and sure does give you a rush",
                    "I would know..",
                    "I sell it for 5,000gp");
                int menu = multi(player, n, "Yes please", "No thankyou");
                if (menu == 0) {
                    long lastElixir = 0;
                    if (player.getCache().hasKey("buy_elixir")) {
                        lastElixir = player.getCache().getLong("buy_elixir");
                    }
                    if (player.getWorld().wallTime() - lastElixir < 24 * 60 * 60 * 1000) {
                        npcsay(player, n, "Wait.. it's you, I recently made an elixir for you",
                            "I don't want to poison my customers",
                            "You'll need to wait before I make you a new one");
                        int time = (int) (86400 - ((player.getWorld().wallTime() - lastElixir) / 1000));
                        player.message("You need to wait: " + DataConversions.getDateFromMsec(time * 1000));
                        return;
                    }
                    if (ifheld(player, ItemId.COINS.id(), 5000)) {
                        say(player, n, "I have the 5,000 gold with me");
                        player.message("you give Apothecary 5,000 gold");
                        player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 5000));
                        mes("Apothecary: starts brewing and fixes to a elixir");
                        delay(3);
                        player.message("Apothecary gives you a mysterious experience elixir.");
                        //TODO: Determine if elixir will be added and indexed ID if so
                        //addItem(p, ItemId.EXPERIENCE_ELIXIR.id(), 1);
                        player.getCache().store("buy_elixir", player.getWorld().wallTime());
                    } else {
                        say(player, n, "Oops, I don't have enough coins");
                        npcsay(player, n, "Ok. I need my money, the ingredients are hard to find");
                    }
                }
            } */
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::APOTHECARY.id());
    }
}
