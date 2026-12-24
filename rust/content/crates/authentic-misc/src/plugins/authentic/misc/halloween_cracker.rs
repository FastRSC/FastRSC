// Translated from fastrsc/content/plugins/authentic/misc/HalloweenCracker.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::npcs::bankers::Bankers;

pub struct HalloweenCracker {
    me: Weak<HalloweenCracker>,
}
impl HalloweenCracker {
    pub const HOLIDAY_WEIGHTS: &'static [i32] = &[9, 10, 8, 5, 9, 10, 8, 5, 25, 25, 25, 22, 21, 22, 26, 26];
    pub const HOLIDAY_IDS: &'static [i32] = &[
        ItemId::WHITE_UNICORN_MASK.id(),
        ItemId::BLOOD_UNICORN_MASK.id(),
        ItemId::BLACK_UNICORN_MASK.id(),
        ItemId::PINK_UNICORN_MASK.id(),
        ItemId::WHITE_WOLF_MASK.id(),
        ItemId::BLOOD_WOLF_MASK.id(),
        ItemId::BLACK_WOLF_MASK.id(),
        ItemId::PINK_WOLF_MASK.id(),
        ItemId::GREEN_HALLOWEEN_MASK.id(),
        ItemId::RED_HALLOWEEN_MASK.id(),
        ItemId::BLUE_HALLOWEEN_MASK.id(),
        ItemId::BLACK_HALLOWEEN_MASK.id(),
        ItemId::PURPLE_HALLOWEEN_MASK.id(),
        ItemId::PINK_HALLOWEEN_MASK.id(),
        ItemId::FOX_MASK.id(),
        ItemId::PESTILENCE_MASK.id(),
    ];
    //, 48, 12, 8};
    pub const PRIZE_WEIGHTS: &'static [i32] = &[48, 48, 12, 12, 20, 48];
    pub const PRIZE_IDS: &'static [i32] = &[
        ItemId::PUMPKIN.id(),
        ItemId::CHOCOLATE_BAR.id(),
        ItemId::ROBE_OF_ZAMORAK_TOP.id(),
        ItemId::ROBE_OF_ZAMORAK_BOTTOM.id(),
        ItemId::UNHOLY_SYMBOL_OF_ZAMORAK.id(),
        ItemId::NOTHING_REROLL4.id(),
    ];
    pub const TRICK_WEIGHTS: &'static [i32] = &[48, 52, 52, 52, 52];
    pub const TRICK_IDS: &'static [i32] = &[
        ItemId::COAL.id(),
        ItemId::COOKING_APPLE.id(),
        ItemId::ROTTEN_APPLES.id(),
        ItemId::BURNT_SHARK.id(),
        ItemId::WORM_CRUNCHIES.id(),
    ];
    pub const BLACK_PRIZE_WEIGHTS: &'static [i32] = &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
    pub const BLACK_PRIZE_IDS: &'static [i32] = &[
        ItemId::BLACK_PLATE_MAIL_BODY.id(),
        ItemId::LARGE_BLACK_HELMET.id(),
        ItemId::BLACK_PLATE_MAIL_LEGS.id(),
        ItemId::BLACK_PLATE_MAIL_TOP.id(),
        ItemId::BLACK_DAGGER.id(),
        ItemId::BLACK_SHORT_SWORD.id(),
        ItemId::BLACK_LONG_SWORD.id(),
        ItemId::BLACK_2_HANDED_SWORD.id(),
        ItemId::BLACK_SCIMITAR.id(),
        ItemId::BLACK_AXE.id(),
        ItemId::BLACK_BATTLE_AXE.id(),
        ItemId::BLACK_MACE.id(),
        ItemId::BLACK_CHAIN_MAIL_BODY.id(),
        ItemId::BLACK_SQUARE_SHIELD.id(),
        ItemId::BLACK_KITE_SHIELD.id(),
        ItemId::BLACK_PLATED_SKIRT.id(),
        ItemId::MEDIUM_BLACK_HELMET.id(),
        ItemId::BLACK_THROWING_KNIFE.id(),
    ];
    pub const RUNE_PRIZE_WEIGHTS: &'static [i32] =
        &[11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 6, 6, 2];
    pub const RUNE_PRIZE_IDS: &'static [i32] = &[
        ItemId::RUNE_LONG_SWORD.id(),
        ItemId::RUNE_2_HANDED_SWORD.id(),
        ItemId::RUNE_BATTLE_AXE.id(),
        ItemId::RUNE_MACE.id(),
        ItemId::LARGE_RUNE_HELMET.id(),
        ItemId::RUNE_DAGGER.id(),
        ItemId::RUNE_SHORT_SWORD.id(),
        ItemId::RUNE_SCIMITAR.id(),
        ItemId::MEDIUM_RUNE_HELMET.id(),
        ItemId::RUNE_CHAIN_MAIL_BODY.id(),
        ItemId::RUNE_PLATE_MAIL_BODY.id(),
        ItemId::RUNE_PLATE_MAIL_LEGS.id(),
        ItemId::RUNE_SQUARE_SHIELD.id(),
        ItemId::RUNE_KITE_SHIELD.id(),
        ItemId::RUNE_AXE.id(),
        ItemId::RUNE_SKIRT.id(),
        ItemId::RUNE_PLATE_MAIL_TOP.id(),
        ItemId::RUNE_ARROWS.id(),
        ItemId::RUNE_THROWING_DART.id(),
        ItemId::RUNE_THROWING_KNIFE.id(),
        ItemId::RUNE_SPEAR.id(),
        ItemId::RUNE_PICKAXE.id(),
        ItemId::DRAGON_AXE.id(),
        ItemId::DRAGON_SWORD.id(),
        ItemId::DRAGON_MEDIUM_HELMET.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<HalloweenCracker>> {
        Ok(Rc::new_cyclic(|me| HalloweenCracker { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HalloweenCracker> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_prize_id(&self, cx: &Cx, player: Player) -> Result<i32> {
        let mut prize_id: i32 = formulae::weighted_random_choice(
            cx,
            Arr::of(HalloweenCracker::PRIZE_IDS),
            Arr::of(HalloweenCracker::PRIZE_WEIGHTS),
        )?;
        if prize_id == ItemId::NOTHING_REROLL.id() {
            prize_id = formulae::calculate_gem_drop(cx, player)?;
        } else if prize_id == ItemId::NOTHING_REROLL2.id() {
            prize_id = formulae::weighted_random_choice(
                cx,
                Arr::of(HalloweenCracker::RUNE_PRIZE_IDS),
                Arr::of(HalloweenCracker::RUNE_PRIZE_WEIGHTS),
            )?;
        } else if prize_id == ItemId::NOTHING_REROLL3.id() {
            prize_id = formulae::weighted_random_choice(
                cx,
                Arr::of(HalloweenCracker::BLACK_PRIZE_IDS),
                Arr::of(HalloweenCracker::BLACK_PRIZE_WEIGHTS),
            )?;
        } else if prize_id == ItemId::NOTHING_REROLL4.id() {
            prize_id = formulae::weighted_random_choice(
                cx,
                Arr::of(HalloweenCracker::TRICK_IDS),
                Arr::of(HalloweenCracker::TRICK_WEIGHTS),
            )?;
        }
        if prize_id == ItemId::NOTHING.id() {
            // RDT missed Drag Shield
            prize_id = ItemId::FEATHER.id();
        }
        return Ok(prize_id);
    }
}
impl UseNpcTrigger for HalloweenCracker {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((in_array(cx, npc.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))? && (!item.get_noted(cx)?))
            && (item.get_catalog_id(cx)? == ItemId::HALLOWEEN_CRACKER.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::HALLOWEEN_CRACKER.id() {
                if (player.is_iron_man(cx, IronmanMode::Ironman.id())?
                    || player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                    || player.is_iron_man(cx, IronmanMode::Hardcore.id())?
                {
                    say(cx, Some(player), Some(npc), &["Would you pull this cracker with me?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["very good, let me help you out with the cracker"]).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::HALLOWEEN_CRACKER.id())?))?
                        > ((-1) as i64)
                    {
                        thinkbubble(cx, Some(item))?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("The banker pulls the halloween cracker on you"),
                        )?;
                        delay_none(cx).await?;
                        let holiday_id: i32 = formulae::weighted_random_choice(
                            cx,
                            Arr::of(HalloweenCracker::HOLIDAY_IDS),
                            Arr::of(HalloweenCracker::HOLIDAY_WEIGHTS),
                        )?;
                        let prize_id: i32 = self.get_prize_id(cx, player)?;
                        let mask: Item = Item::new(cx, holiday_id)?;
                        let prize: Item = Item::new(cx, prize_id)?;
                        player.message(cx, Some("You get the prize from the cracker"))?;
                        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(mask))?;
                        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    } else {
                        npcsay(cx, Some(player), Some(npc), &["wait where'd it go..."]).await?;
                    }
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
impl UsePlayerTrigger for HalloweenCracker {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::HALLOWEEN_CRACKER.id() {
                if (other_player.is_iron_man(cx, 1)? || other_player.is_iron_man(cx, 2)?)
                    || other_player.is_iron_man(cx, 3)?
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "{} is an Ironman. {} stands alone.",
                            other_player.get_username(cx)?,
                            (if other_player.is_male(cx)? { "He".to_string() } else { "She".to_string() })
                        )),
                    )?;
                    return Ok(());
                }
                if ((!nn(&config(cx)?)?.can_use_cracker_on_self(cx)?) && (!player.is_admin(cx)?)) && {
                    let this: &str = &nn(&player.get_current_ip(cx)?)?;
                    other_player
                        .get_current_ip(cx)?
                        .as_deref()
                        .is_some_and(|x| fastrsc_java::string::equals_ignore_case(this, x))
                } {
                    player.message(
                        cx,
                        Some(&format!(
                            "{} does not want to pull a cracker with you...",
                            other_player.get_username(cx)?
                        )),
                    )?;
                    return Ok(());
                }
                player
                    .get_update_flags(cx)?
                    .set_chat_message(cx, Some(ChatMessage::new(cx, Some(player.into()), "Trick or treat?", None)?))?;
                player.face(cx, Some(other_player.into()))?;
                other_player.face(cx, Some(player.into()))?;
                if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
                    return Ok(());
                }
                delay_none(cx).await?;
                thinkbubble(cx, Some(item))?;
                player
                    .message(cx, Some(&format!("You pull the cracker with {}...", other_player.get_username(cx)?)))?;
                other_player
                    .message(cx, Some(&format!("{} is pulling a cracker with you...", player.get_username(cx)?)))?;
                delay_none(cx).await?;
                // The other player may have left during the pull; the cracker goes back, a deliberate deviation (design §2, U180).
                if other_player.is_removed(cx)? {
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(item))?;
                    return Ok(());
                }
                let holiday_id: i32 = formulae::weighted_random_choice(
                    cx,
                    Arr::of(HalloweenCracker::HOLIDAY_IDS),
                    Arr::of(HalloweenCracker::HOLIDAY_WEIGHTS),
                )?;
                let prize_id: i32 = self.get_prize_id(cx, player)?;
                let mask: Item = Item::new(cx, holiday_id)?;
                let prize: Item = Item::new(cx, prize_id)?;
                if data_conversions::random(cx, 0, 1)? == 1 {
                    player.message(
                        cx,
                        Some(&format!(
                            "Out comes a {}!",
                            fastrsc_java::string::to_lower_case(
                                &nn(&mask.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    other_player.message(
                        cx,
                        Some(&format!(
                            "You got the {}!",
                            fastrsc_java::string::to_lower_case(
                                &nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{} got the {}!",
                            other_player.get_username(cx)?,
                            fastrsc_java::string::to_lower_case(
                                &nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(mask))?;
                    let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                } else {
                    other_player.message(
                        cx,
                        Some(&format!(
                            "Out comes a {}!",
                            fastrsc_java::string::to_lower_case(
                                &nn(&mask.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    other_player.message(
                        cx,
                        Some(&format!(
                            "{} got the {}!",
                            player.get_username(cx)?,
                            fastrsc_java::string::to_lower_case(
                                &nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "You got a {}!",
                            fastrsc_java::string::to_lower_case(
                                &nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(mask))?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                }
            }
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::HALLOWEEN_CRACKER.id());
    }
}
// hit the trick items
/*
ItemId.NOTHING_REROLL3.id(), // Roll for a Black items
ItemId.NOTHING_REROLL2.id(), // Roll for a good items
ItemId.NOTHING_REROLL.id(), // hit the RDT
 */
