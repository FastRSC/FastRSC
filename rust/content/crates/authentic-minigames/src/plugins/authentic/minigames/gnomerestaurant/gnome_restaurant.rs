// Translated from fastrsc/content/plugins/authentic/minigames/gnomerestaurant/GnomeRestaurant.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::reset_gnome_cooking;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeRestaurant {
    me: Weak<GnomeRestaurant>,
}
impl GnomeRestaurant {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeRestaurant>> {
        Ok(Rc::new_cyclic(|me| GnomeRestaurant { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeRestaurant> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn randomize_job(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let randomize: i32 = data_conversions::random(cx, 0, 8)?;
        if randomize == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["can you make me a two worm batta's, one toad batta...", "...and one veg batta please"],
            )
            .await?;
            say(cx, Some(player), Some(n), &["ok then"]).await?;
        } else if randomize == 1 {
            npcsay(cx, Some(player), Some(n), &["ok, i need a choc bomb, two choc crunchies and two toad crunchies"])
                .await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        } else if randomize == 2 {
            npcsay(cx, Some(player), Some(n), &["i need two portions of choc crunchies please"]).await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        } else if randomize == 3 {
            npcsay(cx, Some(player), Some(n), &["i just need one choc bomb and two choc crunchies please"]).await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        } else if randomize == 4 {
            npcsay(cx, Some(player), Some(n), &["excellent, i need two veg batta's and one worm hole"]).await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        } else if randomize == 5 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["can you make me a one veg ball, one twisted toads legs...", "...and one worm hole please"],
            )
            .await?;
            say(cx, Some(player), Some(n), &["ok then"]).await?;
        } else if randomize == 6 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["i need one cheese and tomato batta,one veg ball...", "...and two portions of worm crunchies please"],
            )
            .await?;
            say(cx, Some(player), Some(n), &["ok, i'll do my best"]).await?;
        } else if randomize == 7 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "can you make a two spice crunchies, one fruit batta...",
                    "...a choc bomb and a veg ball please chef",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["i'll try"]).await?;
        } else if randomize == 8 {
            npcsay(cx, Some(player), Some(n), &["i just need one tangled toads legs and two worm crunchies please"])
                .await?;
            say(cx, Some(player), Some(n), &["ok, i'll do my best"]).await?;
        }
        if !player.get_cache(cx)?.has_key(cx, Some("gnome_restaurant_job"))? {
            player.get_cache(cx)?.set(cx, "gnome_restaurant_job", randomize)?;
        }
        Ok(())
    }
    pub async fn my_current_job(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let job: i32 = player.get_cache(cx)?.get_int(cx, "gnome_restaurant_job")?;
        if job == 0 {
            npcsay(cx, Some(player), Some(n), &["hello again, are the dishes ready?"]).await?;
            if (ifheld(cx, player, ItemId::WORM_BATTA.id(), 2)?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::VEG_BATTA.id(), Some(false))?)
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TOAD_BATTA.id(), Some(false))?
            {
                say(cx, Some(player), Some(n), &["all done, here you go"]).await?;
                mes(cx, &["you give aluft two worm batta's a veg batta and a toad batta"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if ((!ifheld(cx, player, ItemId::WORM_BATTA.id(), 2)?)
                    || (!ifheld(cx, player, ItemId::VEG_BATTA.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::TOAD_BATTA.id(), 1)?)
                {
                    return Ok(());
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 425, true)?;
                for i in 0..2 {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WORM_BATTA.id())?))?;
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::VEG_BATTA.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TOAD_BATTA.id())?))?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 45 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 45)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "i need  two worm batta's, one toad batta",
                        "...and one veg batta please",
                        "be as quick as you can",
                    ],
                )
                .await?;
                return Ok(());
            }
        } else if job == 1 {
            npcsay(cx, Some(player), Some(n), &["hello again, are the dishes ready?"]).await?;
            if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CHOCOLATE_BOMB.id(), Some(false))?
                && ifheld(cx, player, ItemId::CHOC_CRUNCHIES.id(), 2)?)
                && ifheld(cx, player, ItemId::TOAD_CRUNCHIES.id(), 2)?
            {
                say(cx, Some(player), Some(n), &["here you go aluft"]).await?;
                mes(cx, &["you give aluft choc bomb, two choc crunchies and two toad crunchies"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if ((!ifheld(cx, player, ItemId::CHOCOLATE_BOMB.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::CHOC_CRUNCHIES.id(), 2)?))
                    || (!ifheld(cx, player, ItemId::TOAD_CRUNCHIES.id(), 2)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_BOMB.id())?))?;
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOC_CRUNCHIES.id())?))?;
                }
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TOAD_CRUNCHIES.id())?))?;
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 675, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 75 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 75)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "ok, i need a choc bomb, two choc crunchies and two toad crunchies",
                        "don't take too long",
                        "it's a full house tonight",
                    ],
                )
                .await?;
                return Ok(());
            }
        } else if job == 2 {
            npcsay(cx, Some(player), Some(n), &["hello again traveller how did you do?"]).await?;
            if ifheld(cx, player, ItemId::CHOC_CRUNCHIES.id(), 2)? {
                say(cx, Some(player), Some(n), &["here you go aluft"]).await?;
                mes(cx, &["you aluft two portions of choc crunchies"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if !ifheld(cx, player, ItemId::CHOC_CRUNCHIES.id(), 2)? {
                    return Ok(());
                }
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOC_CRUNCHIES.id())?))?;
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 300, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 30 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 30)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(cx, Some(player), Some(n), &["i just need two choc crunchies", "should be easy"]).await?;
                return Ok(());
            }
        } else if job == 3 {
            npcsay(cx, Some(player), Some(n), &["hello again traveller how did you do?"]).await?;
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CHOCOLATE_BOMB.id(), Some(false))?
                && ifheld(cx, player, ItemId::CHOC_CRUNCHIES.id(), 2)?
            {
                say(cx, Some(player), Some(n), &["here you go aluft"]).await?;
                mes(cx, &["you give aluft one choc bomb and two choc crunchies"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::CHOCOLATE_BOMB.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::CHOC_CRUNCHIES.id(), 2)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_BOMB.id())?))?;
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOC_CRUNCHIES.id())?))?;
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 425, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 45 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 45)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(cx, Some(player), Some(n), &["i need one choc bomb and two choc crunchies please"]).await?;
                return Ok(());
            }
        } else if job == 4 {
            npcsay(cx, Some(player), Some(n), &["hello again traveller how did you do?"]).await?;
            if ifheld(cx, player, ItemId::VEG_BATTA.id(), 2)?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WORM_HOLE.id(), Some(false))?
            {
                say(cx, Some(player), Some(n), &["here you go aluft"]).await?;
                mes(cx, &["you give aluft two veg batta's and a worm hole"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::VEG_BATTA.id(), 2)?)
                    || (!ifheld(cx, player, ItemId::WORM_HOLE.id(), 1)?)
                {
                    return Ok(());
                }
                for i in 0..2 {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::VEG_BATTA.id())?))?;
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WORM_HOLE.id())?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 425, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 45 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 45)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "ok, i need two veg batta's and one worm hole",
                        "ok, but try not to take too long",
                        "it's a full house tonight",
                    ],
                )
                .await?;
                return Ok(());
            }
        } else if job == 5 {
            npcsay(cx, Some(player), Some(n), &["hello again, are the dishes ready?"]).await?;
            if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::VEGBALL.id(), Some(false))?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TANGLED_TOADS_LEGS.id(), Some(false))?)
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WORM_HOLE.id(), Some(false))?
            {
                say(cx, Some(player), Some(n), &["all done, here you go"]).await?;
                mes(cx, &["you give aluft one veg ball, one twisted toads legs and one worm hole"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if ((!ifheld(cx, player, ItemId::VEGBALL.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::TANGLED_TOADS_LEGS.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::WORM_HOLE.id(), 1)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::VEGBALL.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TANGLED_TOADS_LEGS.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WORM_HOLE.id())?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 425, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 45 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 45)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["i need  one veg ball, one twisted toads legs...", "...and one worm hole please"],
                )
                .await?;
                return Ok(());
            }
        } else if job == 6 {
            npcsay(cx, Some(player), Some(n), &["hello again traveller how did you do?"]).await?;
            if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CHEESE_AND_TOMATO_BATTA.id(), Some(false))?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::VEGBALL.id(), Some(false))?)
                && ifheld(cx, player, ItemId::WORM_CRUNCHIES.id(), 2)?
            {
                mes(cx, &["you give one cheese and tomato batta,one veg ball..."])?;
                delay(cx, 3).await?;
                mes(cx, &["...and two portions of worm crunchies"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if ((!ifheld(cx, player, ItemId::CHEESE_AND_TOMATO_BATTA.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::VEGBALL.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::WORM_CRUNCHIES.id(), 2)?)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::CHEESE_AND_TOMATO_BATTA.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::VEGBALL.id())?))?;
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WORM_CRUNCHIES.id())?))?;
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 550, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 60 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 60)?;
            } else {
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "i need one cheese and tomato batta,one veg ball...",
                        "...and two portions of worm crunchies please",
                    ],
                )
                .await?;
                return Ok(());
            }
        } else if job == 7 {
            // intentional glitch on minigame, see https://youtu.be/jtc97eKmFWc?t=806
            npcsay(cx, Some(player), Some(n), &["hello again, are the dishes ready?"]).await?;
            if ((ifheld(cx, player, ItemId::SPICE_CRUNCHIES.id(), 2)?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FRUIT_BATTA.id(), Some(false))?)
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CHOCOLATE_BOMB.id(), Some(false))?)
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::VEGBALL.id(), Some(false))?
            {
                say(cx, Some(player), Some(n), &["all done, here you go"]).await?;
                mes(cx, &["you give aluft the tangled toads legs and two worm crunchies"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if (((!ifheld(cx, player, ItemId::SPICE_CRUNCHIES.id(), 2)?)
                    || (!ifheld(cx, player, ItemId::FRUIT_BATTA.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::CHOCOLATE_BOMB.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::VEGBALL.id(), 1)?)
                {
                    return Ok(());
                }
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SPICE_CRUNCHIES.id())?))?;
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FRUIT_BATTA.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_BOMB.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::VEGBALL.id())?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 425, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 45 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 45)?;
            } else {
                // dialogue recreated
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["i need  two spice crunchies, one fruit batta...", "...a choc bomb and a veg ball please"],
                )
                .await?;
                return Ok(());
            }
        } else if job == 8 {
            // recreated job from message on job 7
            // made it intentionally glitched
            npcsay(cx, Some(player), Some(n), &["hello again, are the dishes ready?"]).await?;
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TANGLED_TOADS_LEGS.id(), Some(false))?
                && ifheld(cx, player, ItemId::WORM_CRUNCHIES.id(), 2)?
            {
                say(cx, Some(player), Some(n), &["all done, here you go"]).await?;
                mes(cx, &["you give aluft one choc bomb and two choc crunchies"])?;
                delay(cx, 3).await?;
                // The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::TANGLED_TOADS_LEGS.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::WORM_CRUNCHIES.id(), 2)?)
                {
                    return Ok(());
                }
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TANGLED_TOADS_LEGS.id())?))?;
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WORM_CRUNCHIES.id())?))?;
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 425, true)?;
                npcsay(cx, Some(player), Some(n), &["they look great, well done", "here's your share of the profit"])
                    .await?;
                player.message(cx, Some("mr gianne gives you 45 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 45)?;
            } else {
                // dialogue recreated
                say(cx, Some(player), Some(n), &["i'm not done yet"]).await?;
                npcsay(cx, Some(player), Some(n), &["i need one tangled toads legs and two worm crunchies please"])
                    .await?;
                return Ok(());
            }
        }
        player.get_cache(cx)?.remove(cx, Some("gnome_restaurant_job"))?;
        if !player.get_cache(cx)?.has_key(cx, Some("gianne_jobs_completed"))? {
            player.get_cache(cx)?.set(cx, "gianne_jobs_completed", 1)?;
        } else {
            let mut completed_jobs: i32 = player.get_cache(cx)?.get_int(cx, "gianne_jobs_completed")?;
            player.get_cache(cx)?.set(cx, "gianne_jobs_completed", {
                completed_jobs += 1;
                completed_jobs
            })?;
            if completed_jobs >= 250 {
                if player.get_config(cx)?.want_gianne_badge(cx)? {
                    let carrrying_badge: bool =
                        player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GIANNE_BADGE.id(), None)?;
                    let banked_badge: bool = nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::GIANNE_BADGE.id())?;
                    if (!carrrying_badge) && (!banked_badge) {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "my my, what a good chef you have become",
                                "i have this special badge for the services you have offered",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::GIANNE_BADGE.id(), 1)?;
                        delay_none(cx).await?;
                        player.message(cx, Some("you are given a special badge"))?;
                    }
                }
                if !player.get_cache(cx)?.has_key(cx, Some("gianne_complete_feed"))? {
                    player.send_mini_game_complete(
                        cx,
                        self.get_mini_game_id(cx)?,
                        Some("They have completed over 250 orders!".to_string()),
                    )?;
                    player.get_cache(cx)?.store(cx, Some("gianne_complete_feed"), true)?;
                }
            }
        }
        npcsay(cx, Some(player), Some(n), &["can you stay and make another dish?"]).await?;
        let menu: i32 = multi(cx, player, Some(n), &["sorry aluft, i'm too busy", "i would be glad to help"]).await?;
        if menu == 0 {
            npcsay(cx, Some(player), Some(n), &["no worries, let me know when you're free"]).await?;
        } else if menu == 1 {
            npcsay(cx, Some(player), Some(n), &["your a life saver"]).await?;
            self.randomize_job(cx, player, n).await?;
        }
        Ok(())
    }
    pub async fn start_gnome_restaurant(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["hello"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "well hello there,you hungry..",
                "you come to the right place",
                "eat green, eat gnome cruisine",
                "my waiter will be glad to take your order",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["thanks"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["on the other hand if you looking for some work", "i have a cook's position available"],
        )
        .await?;
        let menu: i32 = multi(cx, player, Some(npc), &["no thanks i'm no cook", "ok i'll give it a go"]).await?;
        if menu == 0 {
            npcsay(cx, Some(player), Some(npc), &["in that case please, eat and enjoy"]).await?;
        } else if menu == 1 {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "well that's great",
                    "of course i'll have to see what you're like first",
                    "here, have a look at our menu",
                ],
            )
            .await?;
            player.message(cx, Some("Aluft gives you a cook book"))?;
            give(cx, Some(player), ItemId::GIANNE_COOK_BOOK.id(), 1)?;
            player.get_cache(cx)?.set(cx, "gnome_cooking", 1)?;
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &["when you've had a look come back...", "... and i'll let you prepare a few dishes"],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["good stuff"]).await?;
        }
        Ok(())
    }
    pub async fn assign_cheese_tomato_batta(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["hi mr gianne"]).await?;
        npcsay(cx, Some(player), Some(npc), &["hello my good friend", "what did you think"]).await?;
        say(cx, Some(player), Some(npc), &["I'm not too sure about toads legs"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "they're a gnome delicacy, you'll love them",
                "but we'll start with something simple",
                "can you make me a cheese and tomato gnome batta",
            ],
        )
        .await?;
        npcsay(cx, Some(player), Some(npc), &["here's what you need"]).await?;
        mes(cx, &["aluft gives you one tomato, some cheese..."])?;
        delay(cx, 2).await?;
        give(cx, Some(player), ItemId::TOMATO.id(), 1)?;
        give(cx, Some(player), ItemId::CHEESE.id(), 1)?;
        player.message(cx, Some("...some equa leaves and some plain dough"))?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        give(cx, Some(player), ItemId::GIANNE_DOUGH.id(), 1)?;
        player.get_cache(cx)?.set(cx, "gnome_cooking", 2)?;
        say(cx, Some(player), Some(npc), &["thanks"]).await?;
        npcsay(cx, Some(player), Some(npc), &["Let me know how you get on"]).await?;
        Ok(())
    }
    pub async fn assign_chocolate_bomb(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["no problem, it was easy"]).await?;
        mes(cx, &["you give aluft the gnome batta"])?;
        delay(cx, 3).await?;
        // The cheese and tomato batta may be gone by the end of the handover, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHEESE_AND_TOMATO_BATTA.id())?))?
            == ((-1) as i64)
        {
            return Ok(());
        }
        player.message(cx, Some("he takes a bite"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "not bad...not bad at all",
                "ok now for something a little harder",
                "try and make me a choc bomb.. they're my favorite",
                "here's what you need",
            ],
        )
        .await?;
        mes(cx, &["aluft gives you four bars of chocolate"])?;
        delay(cx, 2).await?;
        give(cx, Some(player), ItemId::CHOCOLATE_BAR.id(), 4)?;
        mes(cx, &["some equa leaves, some chocolate dust..."])?;
        delay(cx, 2).await?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        give(cx, Some(player), ItemId::CHOCOLATE_DUST.id(), 1)?;
        player.message(cx, Some("...some gianne dough and some cream"))?;
        give(cx, Some(player), ItemId::GIANNE_DOUGH.id(), 1)?;
        give(cx, Some(player), ItemId::CREAM.id(), 2)?;
        say(cx, Some(player), Some(npc), &["ok aluft, i'll be back soon"]).await?;
        npcsay(cx, Some(player), Some(npc), &["good stuff"]).await?;
        player.get_cache(cx)?.set(cx, "gnome_cooking", 3)?;
        Ok(())
    }
    pub async fn assign_toad_batta(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here you go"]).await?;
        // The choc bomb may be gone by the end of the handover, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_BOMB.id())?))? == ((-1) as i64)
        {
            return Ok(());
        }
        mes(cx, &["you give aluft the choc bomb"])?;
        delay(cx, 2).await?;
        player.message(cx, Some("he takes a bite"))?;
        npcsay(cx, Some(player), Some(npc), &["yes, yes, yes, that's superb", "i'm really impressed"]).await?;
        say(cx, Some(player), Some(npc), &["i'm glad"]).await?;
        npcsay(cx, Some(player), Some(npc), &["ok then, now can you make me a toad batta", "here's what you need"])
            .await?;
        give(cx, Some(player), ItemId::GIANNE_DOUGH.id(), 1)?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        give(cx, Some(player), ItemId::GNOME_SPICE.id(), 1)?;
        mes(cx, &["mr gianne gives you some dough, some equaleaves..."])?;
        delay(cx, 3).await?;
        player.message(cx, Some("...and some gnome spice"))?;
        npcsay(cx, Some(player), Some(npc), &["i'm afraid all are toads legs are served fresh"]).await?;
        say(cx, Some(player), Some(npc), &["nice!"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "so you'll need to go to the swamp on ground level",
                "and catch a toad",
                "let me know when the batta's ready",
            ],
        )
        .await?;
        player.get_cache(cx)?.set(cx, "gnome_cooking", 4)?;
        Ok(())
    }
    pub async fn assign_worm_hole(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here you go, easy"]).await?;
        mes(cx, &["you give mr gianne the toad batta"])?;
        delay(cx, 3).await?;
        // The toad batta may be gone by the end of the handover, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TOAD_BATTA.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("he takes a bite"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["ooh, that's some good toad", "very nice", "let's see if you can make a worm hole"],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["a wormhole?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "yes, it's in the cooking guide i gave you",
                "you'll have to get the worms from the swamp",
                "but here's everything else you'll need",
                "let me know when your done",
            ],
        )
        .await?;
        give(cx, Some(player), ItemId::GIANNE_DOUGH.id(), 1)?;
        give(cx, Some(player), ItemId::ONION.id(), 2)?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        player.get_cache(cx)?.set(cx, "gnome_cooking", 5)?;
        Ok(())
    }
    pub async fn assign_toad_crunchies(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here, see what you think"]).await?;
        mes(cx, &["you give mr gianne the worm hole"])?;
        delay(cx, 3).await?;
        // The worm hole may be gone by the end of the handover, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WORM_HOLE.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("he takes a bite"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "hmm, that's actually really good",
                "how about you make me some toad crunchies for desert",
                "then i'll decide whether i can take you on",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["toad crunchies?"]).await?;
        npcsay(cx, Some(player), Some(npc), &["that's right, here's all you need", "except the toad"]).await?;
        give(cx, Some(player), ItemId::GIANNE_DOUGH.id(), 1)?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        player.message(cx, Some("mr gianne gives you some gianne dough and some equa leaves"))?;
        npcsay(cx, Some(player), Some(npc), &["let me know when your done"]).await?;
        player.get_cache(cx)?.set(cx, "gnome_cooking", 6)?;
        Ok(())
    }
    pub async fn complete_gnome_restaurant(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here, try it"]).await?;
        mes(cx, &["you give mr gianne the toad crunchie"])?;
        delay(cx, 3).await?;
        // The toad crunchies may be gone by the end of the line, a deliberate deviation (design §2, U182).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TOAD_CRUNCHIES.id())?))? == ((-1) as i64)
        {
            return Ok(());
        }
        player.message(cx, Some("he takes a bite"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "well for a human you certainly can cook",
                "i'd love to have you on the team",
                "if you ever want to make some money",
                "or want to improve your cooking skills just come and see me",
                "i'll tell you what meals i need, and if you can, you make them",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["what about ingredients?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "well you know where to find toads and worms",
                "you can buy the rest from hudo glenfad the grocer",
                "i'll always pay you much more for the meal than you paid for the ingredients",
                "and it's a great way to improve your cooking skills",
            ],
        )
        .await?;
        player.get_cache(cx)?.set(cx, "gnome_cooking", 7)?;
        // COMPLETED TUTORIAL!
        Ok(())
    }
}
impl MiniGameInterface for GnomeRestaurant {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::GNOME_RESTAURANT);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Gnome Restaurant (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-game complete handled already
    }
}
impl DropObjTrigger for GnomeRestaurant {
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((item.get_catalog_id(cx)? == ItemId::GNOMECRUNCHIE.id())
                || (item.get_catalog_id(cx)? == ItemId::GNOMEBOWL.id()))
                || (item.get_catalog_id(cx)? == ItemId::GNOMEBATTA.id())
            {
                reset_gnome_cooking(cx, player)?;
            }
            Ok(())
        })
    }
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(false);
    }
}
impl OpInvTrigger for GnomeRestaurant {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GIANNE_COOK_BOOK.id());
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
            if item.get_catalog_id(cx)? == ItemId::GIANNE_COOK_BOOK.id() {
                player.message(cx, Some("you open aluft's cook book"))?;
                player.message(cx, Some("inside are various gnome dishes"))?;
                let menu: i32 = multi_player_strs(cx, player, &["gnomebattas", "gnomebakes", "gnomecrunchies"]).await?;
                if menu == 0 {
                    let batta_menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["cheese and tomato batta", "toad batta", "worm batta", "fruit batta", "veg batta"],
                    )
                    .await?;
                    if batta_menu == 0 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Cheese and tomato batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta, once removed place cheese and then tomato on top% %Place batta in oven once more untill cheese has melted, remove and top with equaleaves.",
                            true,
                        )?;
                    } else if batta_menu == 1 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Toad batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta, mix some equa leaves with your toad's legs and then add some gnomespice% %Place the seasoned toads legs on the batta, add cheese and bake once more.",
                            true,
                        )?;
                    } else if batta_menu == 2 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Worm batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta, mix some gnomespice with a king worm% %Place the seasoned worm on the batta, add cheese and bake once more% %Remove from oven and finish with a sprinkle of equaleaves...yum.",
                            true,
                        )?;
                    } else if batta_menu == 3 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Fruit batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta and remove from oven, then lay four sprigs of equa leaves on the batta and bake once more% %Add chunks of pineapple, orange and lime then finish with a sprinkle of gnomespice.",
                            true,
                        )?;
                    } else if batta_menu == 4 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Veg Batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta then add an onion, two tomatos, one cabbage and some dwellberrys, next place the batta in the oven% %Add some cheese and place in the oven once more% %To finish add a sprinkle of equa leaves.",
                            true,
                        )?;
                    }
                } else if menu == 1 {
                    let bakes_menu: i32 =
                        multi_player_strs(cx, player, &["choc bomb", "veg ball", "wormhole", "tangled toads legs"])
                            .await?;
                    if bakes_menu == 0 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Choc bomb% %Make some gnomebowl dough from the Gianne dough% %Bake the gnome bowl% %Add to the gnomebowl four bars of chocolate and one sprig of equaleaves% %Bake the gnome bowl in an oven% %Next add two portions of cream and finish with a sprinkle of chocolate dust.",
                            true,
                        )?;
                    } else if bakes_menu == 1 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Vegball% %Make some gnomebowl dough from the Gianne dough% %Bake the gnomebowl% %Add two onions,two potatoes and some gnome spice% %Bake the gnomebowl once more% %To finish sprinkle with equaleaves",
                            true,
                        )?;
                    } else if bakes_menu == 2 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Worm hole% %Make some gnomebowl dough from the Gianne dough% %Bake the gnomebowl% %Add six king worms, two onions and some gnome spice% %Bake the gnomebowl once more% %To finish sprinkle with equaleaves",
                            true,
                        )?;
                    } else if bakes_menu == 3 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Tangled toads legs% %Make some gnomebowl dough from the Gianne dough% %Bake the gnomebowl% %Add two portions of cheese, five pairs of toad's legs, two sprigs of equa leaves, some dwell berries and two sprinkle's of gnomespice% %Bake the gnomebowl once more",
                            true,
                        )?;
                    }
                } else if menu == 2 {
                    let crunchies_menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["choc crunchies", "worm crunchies", "toad crunchies", "spice crunchies"],
                    )
                    .await?;
                    if crunchies_menu == 0 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@choc crunchies% %Mix some gnome spice and two bars of chocolate with the Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of chocolate dust",
                            true,
                        )?;
                    } else if crunchies_menu == 1 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@worm crunchies% %Mix some gnome spice, two king worms and some equa leaves with the Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of gnome spice",
                            true,
                        )?;
                    } else if crunchies_menu == 2 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@toad crunchies% %Mix some gnome spice and two pair's of toads legs with the Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of equa leaves",
                            true,
                        )?;
                    } else if crunchies_menu == 3 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@spice crunchies% %Mix three sprinkles of gnomespice and two sprigs of equa leaves with Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of gnome spice",
                            true,
                        )?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GnomeRestaurant {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ALUFT_GIANNE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::ALUFT_GIANNE.id() {
                if !player.get_cache(cx)?.has_key(cx, Some("gnome_cooking"))? {
                    self.start_gnome_restaurant(cx, player, npc).await?;
                } else {
                    let stage: i32 = player.get_cache(cx)?.get_int(cx, "gnome_cooking")?;
                    match stage {
                        // Assigns Cheese and Tomato Batta
                        1 => {
                            self.assign_cheese_tomato_batta(cx, player, npc).await?;
                        }
                        // Returns Cheese and Tomato Batta, Assigns Chocolate Bomb
                        2 => {
                            say(cx, Some(player), Some(npc), &["Hi mr gianne"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["call me aluft"]).await?;
                            say(cx, Some(player), Some(npc), &["ok"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["so how did you get on?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CHEESE_AND_TOMATO_BATTA.id(),
                                Some(false),
                            )? {
                                self.assign_chocolate_bomb(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["erm.. not quite done yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["ok, let me know when you are", "i need one cheese and tomato batta"],
                                )
                                .await?;
                            }
                        }
                        // Returns Chocolate Bomb, Assigns Toad Batta
                        3 => {
                            say(cx, Some(player), Some(npc), &["hi aluft"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["hello there, how did you get on"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CHOCOLATE_BOMB.id(),
                                Some(false),
                            )? {
                                self.assign_toad_batta(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["i haven't made it yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["just follow the instructions carefully", "i need one choc bomb"],
                                )
                                .await?;
                            }
                        }
                        // Returns Toad Batta, Assigns Worm Hole
                        4 => {
                            say(cx, Some(player), Some(npc), &["hi mr gianne"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["aluft"]).await?;
                            say(cx, Some(player), Some(npc), &["sorry, aluft"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["so where's my toad batta?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TOAD_BATTA.id(), Some(false))? {
                                self.assign_worm_hole(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["i'm not done yet"]).await?;
                                npcsay(cx, Some(player), Some(npc), &["ok, quick as you can though"]).await?;
                                say(cx, Some(player), Some(npc), &["no problem"]).await?;
                            }
                        }
                        // Returns Worm Hole, Assigns Toad Crunchies
                        5 => {
                            say(cx, Some(player), Some(npc), &["hello again aluft"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["hello traveller, how did you do?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WORM_HOLE.id(), Some(false))? {
                                self.assign_toad_crunchies(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["i'm not done yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["ok, quick as you can though", "i need one worm hole"],
                                )
                                .await?;
                                say(cx, Some(player), Some(npc), &["no problem"]).await?;
                            }
                        }
                        // Returns Toad Crunchies
                        6 => {
                            say(cx, Some(player), Some(npc), &["hi aluft\""]).await?;
                            npcsay(cx, Some(player), Some(npc), &["hello, how are you getting on?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::TOAD_CRUNCHIES.id(),
                                Some(false),
                            )? {
                                self.complete_gnome_restaurant(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["no luck so for"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["ok then but don't take too long", "i need one toad crunchie"],
                                )
                                .await?;
                            }
                        }
                        // Current Job
                        7 => {
                            if player.get_cache(cx)?.has_key(cx, Some("gnome_restaurant_job"))? {
                                say(cx, Some(player), Some(npc), &["hi aluft"]).await?;
                                self.my_current_job(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["hello again aluft"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["well hello there traveller", "have you come to help me out?"],
                                )
                                .await?;
                                let menu: i32 = multi(
                                    cx,
                                    player,
                                    Some(npc),
                                    &["sorry aluft, i'm too busy", "i would be glad to help"],
                                )
                                .await?;
                                if menu == 0 {
                                    npcsay(cx, Some(player), Some(npc), &["no worries, let me know when you're free"])
                                        .await?;
                                } else if menu == 1 {
                                    npcsay(cx, Some(player), Some(npc), &["good stuff"]).await?;
                                    self.randomize_job(cx, player, npc).await?;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(())
        })
    }
}
