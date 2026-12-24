// Translated from fastrsc/content/plugins/authentic/misc/ChristmasCracker.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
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

pub struct ChristmasCracker {
    me: Weak<ChristmasCracker>,
}
impl ChristmasCracker {
    pub const PHAT_WEIGHTS: &'static [i32] = &[10, 15, 20, 23, 32, 28];
    pub const PHAT_IDS: &'static [i32] = &[
        ItemId::PINK_PARTY_HAT.id(),
        ItemId::BLUE_PARTY_HAT.id(),
        ItemId::GREEN_PARTY_HAT.id(),
        ItemId::WHITE_PARTY_HAT.id(),
        ItemId::RED_PARTY_HAT.id(),
        ItemId::YELLOW_PARTY_HAT.id(),
    ];
    pub const CUSTOM_PHAT_WEIGHTS: &'static [i32] = &[10, 15, 20, 23, 32, 28, 10];
    pub const CUSTOM_PHAT_IDS: &'static [i32] = &[
        ItemId::PINK_PARTY_HAT.id(),
        ItemId::BLUE_PARTY_HAT.id(),
        ItemId::GREEN_PARTY_HAT.id(),
        ItemId::WHITE_PARTY_HAT.id(),
        ItemId::RED_PARTY_HAT.id(),
        ItemId::YELLOW_PARTY_HAT.id(),
        ItemId::BLACK_PARTY_HAT.id(),
    ];
    pub const PRIZE_WEIGHTS: &'static [i32] = &[5, 6, 10, 11, 10, 12, 15, 17, 18, 24];
    pub const PRIZE_IDS: &'static [i32] = &[
        ItemId::LAW_RUNE.id(),
        ItemId::BLACK_DAGGER.id(),
        ItemId::GOLD_RING.id(),
        ItemId::SILK.id(),
        ItemId::HOLY_SYMBOL_OF_SARADOMIN.id(),
        ItemId::IRON_ORE_CERTIFICATE.id(),
        ItemId::CHOCOLATE_SLICE.id(),
        ItemId::SPINACH_ROLL.id(),
        ItemId::SILVER.id(),
        ItemId::CHOCOLATE_BAR.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<ChristmasCracker>> {
        Ok(Rc::new_cyclic(|me| ChristmasCracker { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ChristmasCracker> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseNpcTrigger for ChristmasCracker {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((in_array(cx, npc.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))? && (!item.get_noted(cx)?))
            && (item.get_catalog_id(cx)? == ItemId::CHRISTMAS_CRACKER.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::CHRISTMAS_CRACKER.id() {
                if (player.is_iron_man(cx, IronmanMode::Ironman.id())?
                    || player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                    || player.is_iron_man(cx, IronmanMode::Hardcore.id())?
                {
                    say(cx, Some(player), Some(npc), &["Would you pull this cracker with me?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["very good, let me help you out with the cracker"]).await?;
                    thinkbubble(cx, Some(item))?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("The banker pulls the christmas cracker on you"),
                    )?;
                    delay_none(cx).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
                        return Ok(());
                    }
                    let mut phat_id: i32 = 0;
                    if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                        phat_id = formulae::weighted_random_choice(
                            cx,
                            Arr::of(ChristmasCracker::CUSTOM_PHAT_IDS),
                            Arr::of(ChristmasCracker::CUSTOM_PHAT_WEIGHTS),
                        )?;
                    } else {
                        phat_id = formulae::weighted_random_choice(
                            cx,
                            Arr::of(ChristmasCracker::PHAT_IDS),
                            Arr::of(ChristmasCracker::PHAT_WEIGHTS),
                        )?;
                    }
                    let prize_id: i32 = formulae::weighted_random_choice(
                        cx,
                        Arr::of(ChristmasCracker::PRIZE_IDS),
                        Arr::of(ChristmasCracker::PRIZE_WEIGHTS),
                    )?;
                    let phat: Item = Item::new(cx, phat_id)?;
                    let prize: Item = Item::new(cx, prize_id)?;
                    player.message(cx, Some("You get the prize from the cracker"))?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(phat))?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
impl UsePlayerTrigger for ChristmasCracker {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::CHRISTMAS_CRACKER.id() {
                if ((other_player.is_iron_man(cx, IronmanMode::Ironman.id())?
                    || other_player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                    || other_player.is_iron_man(cx, IronmanMode::Hardcore.id())?)
                    || other_player.is_iron_man(cx, IronmanMode::Transfer.id())?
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
                player.face(cx, Some(other_player.into()))?;
                thinkbubble(cx, Some(item))?;
                player.message(cx, Some("You pull a christmas cracker"))?;
                other_player.message(cx, Some("You pull a christmas cracker"))?;
                delay_none(cx).await?;
                if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
                    return Ok(());
                }
                let mut phat_id: i32 = 0;
                if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                    phat_id = formulae::weighted_random_choice(
                        cx,
                        Arr::of(ChristmasCracker::CUSTOM_PHAT_IDS),
                        Arr::of(ChristmasCracker::CUSTOM_PHAT_WEIGHTS),
                    )?;
                } else {
                    phat_id = formulae::weighted_random_choice(
                        cx,
                        Arr::of(ChristmasCracker::PHAT_IDS),
                        Arr::of(ChristmasCracker::PHAT_WEIGHTS),
                    )?;
                }
                let prize_id: i32 = formulae::weighted_random_choice(
                    cx,
                    Arr::of(ChristmasCracker::PRIZE_IDS),
                    Arr::of(ChristmasCracker::PRIZE_WEIGHTS),
                )?;
                let phat: Item = Item::new(cx, phat_id)?;
                let prize: Item = Item::new(cx, prize_id)?;
                if data_conversions::random(cx, 0, 1)? == 1 {
                    other_player.message(cx, Some("The person you pull the cracker with gets the prize"))?;
                    player.message(cx, Some("You get the prize from the cracker"))?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(phat))?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                } else {
                    // The other player may have left during the pull; the cracker goes back, a deliberate deviation (design §2, U180).
                    if other_player.is_removed(cx)? {
                        give(cx, Some(player), ItemId::CHRISTMAS_CRACKER.id(), 1)?;
                        return Ok(());
                    }
                    player.message(cx, Some("The person you pull the cracker with gets the prize"))?;
                    other_player.message(cx, Some("You get the prize from the cracker"))?;
                    let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(phat))?;
                    let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                }
            }
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::CHRISTMAS_CRACKER.id());
    }
}
