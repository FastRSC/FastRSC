// Written by tools/content-tools (RustPort); not edited by hand.

//! Each plugin class the registry may make, by its Java name: the counterpart of the build's `PortedPlugins`.

use fastrsc_content_api::prelude::*;
use fastrsc_content_api::registry::{Plugin, Triggers};

/// The plugin of that class name, made for the world of `cx`; `None` for a name that is no plugin.
pub fn make(cx: &Cx, name: &str) -> Result<Option<Plugin>> {
    Ok(Some(match name {
        "fastrsc.content.plugins.authentic.commands.Admins" => {
            let p = fastrsc_content_authentic_commands::plugins::authentic::commands::admins::Admins::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.Admins",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.commands.Development" => {
            let p =
                fastrsc_content_authentic_commands::plugins::authentic::commands::development::Development::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.Development",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.commands.Event" => {
            let p = fastrsc_content_authentic_commands::plugins::authentic::commands::event::Event::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.Event",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.commands.Moderator" => {
            let p = fastrsc_content_authentic_commands::plugins::authentic::commands::moderator::Moderator::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.Moderator",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.commands.PlayerModerator" => {
            let p = fastrsc_content_authentic_commands::plugins::authentic::commands::player_moderator::PlayerModerator::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.PlayerModerator",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.commands.RegularPlayer" => {
            let p = fastrsc_content_common::plugins::authentic::commands::regular_player::RegularPlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.RegularPlayer",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.commands.SuperModerator" => {
            let p =
                fastrsc_content_authentic_commands::plugins::authentic::commands::super_moderator::SuperModerator::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.commands.SuperModerator",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.defaults.Default" => {
            let p = fastrsc_content_authentic_defaults::plugins::authentic::defaults::default::Default::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.defaults.Default",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    attack_player: Some(p.clone()),
                    cat_growth: Some(p.clone()),
                    command: Some(p.clone()),
                    drop_obj: Some(p.clone()),
                    escape_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    player_death: Some(p.clone()),
                    player_killed_player: Some(p.clone()),
                    player_login: Some(p.clone()),
                    player_logout: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    player_range_player: Some(p.clone()),
                    remove_obj: Some(p.clone()),
                    spell_inv: Some(p.clone()),
                    spell_loc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    spell_player: Some(p.clone()),
                    startup: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    timed_event: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    use_obj: Some(p.clone()),
                    use_player: Some(p.clone()),
                    wear_obj: Some(p.clone()),
                    wine_ferment: Some(p.clone()),
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.defaults.DoorAction" => {
            let p = fastrsc_content_authentic_defaults::plugins::authentic::defaults::door_action::DoorAction::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.defaults.DoorAction",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.defaults.Ladders" => {
            let p = fastrsc_content_authentic_defaults::plugins::authentic::defaults::ladders::Ladders::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.defaults.Ladders",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.ArravInvUseOnPlayer" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::arrav_inv_use_on_player::ArravInvUseOnPlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.ArravInvUseOnPlayer",
                triggers: Triggers { use_player: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.Cactus" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::cactus::Cactus::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.Cactus",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.Cow" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::cow::Cow::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.Cow",
                triggers: Triggers { use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.Drinkables" => {
            let p =
                fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::drinkables::Drinkables::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.Drinkables",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.Eating" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::eating::Eating::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.Eating",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.EventPartyChest" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::event_party_chest::EventPartyChest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.EventPartyChest",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.InvAction" => {
            let p =
                fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::inv_action::InvAction::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.InvAction",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.InvItemPoisoning" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::inv_item_poisoning::InvItemPoisoning::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.InvItemPoisoning",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.InvUseOnItem" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::inv_use_on_item::InvUseOnItem::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.InvUseOnItem",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.PotFlour" => {
            let p =
                fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::pot_flour::PotFlour::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.PotFlour",
                triggers: Triggers { take_obj: Some(p.clone()), use_obj: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.Refill" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::refill::Refill::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.Refill",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.SandPit" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::sand_pit::SandPit::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.SandPit",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.SeersPartyChest" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::seers_party_chest::SeersPartyChest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.SeersPartyChest",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.SoilMound" => {
            let p =
                fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::soil_mound::SoilMound::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.SoilMound",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.itemactions.SpinningWheel" => {
            let p = fastrsc_content_authentic_itemactions::plugins::authentic::itemactions::spinning_wheel::SpinningWheel::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.itemactions.SpinningWheel",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.barcrawl.AlfredGrimhandBarCrawl" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::barcrawl::alfred_grimhand_bar_crawl::AlfredGrimhandBarCrawl::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.barcrawl.AlfredGrimhandBarCrawl",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.fishingtrawler.BailingBucket" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::fishingtrawler::bailing_bucket::BailingBucket::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.fishingtrawler.BailingBucket",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.fishingtrawler.ExitBarrel" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::fishingtrawler::exit_barrel::ExitBarrel::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.fishingtrawler.ExitBarrel",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.fishingtrawler.FillHole" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::fishingtrawler::fill_hole::FillHole::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.fishingtrawler.FillHole",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.fishingtrawler.InspectNet" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::fishingtrawler::inspect_net::InspectNet::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.fishingtrawler.InspectNet",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.fishingtrawler.Murphy" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::fishingtrawler::murphy::Murphy::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.fishingtrawler.Murphy",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.fishingtrawler.TrawlerCatch" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::fishingtrawler::trawler_catch::TrawlerCatch::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.fishingtrawler.TrawlerCatch",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeBall" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomeball::gnome_ball::GnomeBall::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeBall",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    use_player: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeNpcs" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomeball::gnome_npcs::GnomeNpcs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeNpcs",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomebar.DrinkMixing" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomebar::drink_mixing::DrinkMixing::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomebar.DrinkMixing",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomebar.GnomeBar" => {
            let p =
                fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomebar::gnome_bar::GnomeBar::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomebar.GnomeBar",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomebar.GnomeBartending" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomebar::gnome_bartending::GnomeBartending::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomebar.GnomeBartending",
                triggers: Triggers { op_inv: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeCooking" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomerestaurant::gnome_cooking::GnomeCooking::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeCooking",
                triggers: Triggers { op_inv: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeMixing" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomerestaurant::gnome_mixing::GnomeMixing::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeMixing",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeRestaurant" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomerestaurant::gnome_restaurant::GnomeRestaurant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeRestaurant",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeSlice" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomerestaurant::gnome_slice::GnomeSlice::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.GnomeSlice",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.SwampToads" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::gnomerestaurant::swamp_toads::SwampToads::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.gnomerestaurant.SwampToads",
                triggers: Triggers { op_inv: Some(p.clone()), take_obj: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.kittencare.KittenMessageSolver" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::kittencare::kitten_message_solver::KittenMessageSolver::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.kittencare.KittenMessageSolver",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.kittencare.KittenToCat" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::kittencare::kitten_to_cat::KittenToCat::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.kittencare.KittenToCat",
                triggers: Triggers {
                    cat_growth: Some(p.clone()),
                    drop_obj: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.mage_arena.Chamber_Guardian" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::mage_arena::chamber_guardian::Chamber_Guardian::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.mage_arena.Chamber_Guardian",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.mage_arena.Gundai" => {
            let p =
                fastrsc_content_authentic_minigames::plugins::authentic::minigames::mage_arena::gundai::Gundai::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.mage_arena.Gundai",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.mage_arena.Lundail" => {
            let p =
                fastrsc_content_authentic_minigames::plugins::authentic::minigames::mage_arena::lundail::Lundail::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.mage_arena.Lundail",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.minigames.mage_arena.MageArena" => {
            let p = fastrsc_content_authentic_minigames::plugins::authentic::minigames::mage_arena::mage_arena::MageArena::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.minigames.mage_arena.MageArena",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    player_death: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Bones" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::bones::Bones::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Bones",
                triggers: Triggers { op_inv: Some(p.clone()), use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Cannon" => {
            let p = fastrsc_content_common::plugins::authentic::misc::cannon::Cannon::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Cannon",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Casket" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::casket::Casket::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Casket",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.ChristmasCracker" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::christmas_cracker::ChristmasCracker::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.ChristmasCracker",
                triggers: Triggers { use_npc: Some(p.clone()), use_player: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.CoalTrucks" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::coal_trucks::CoalTrucks::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.CoalTrucks",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.CrystalChest" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::crystal_chest::CrystalChest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.CrystalChest",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.CutWeb" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::cut_web::CutWeb::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.CutWeb",
                triggers: Triggers { op_bound: Some(p.clone()), use_bound: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.DeadTree" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::dead_tree::DeadTree::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.DeadTree",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.DiskOfReturning" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::disk_of_returning::DiskOfReturning::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.DiskOfReturning",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.DragonstoneAmulet" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::dragonstone_amulet::DragonstoneAmulet::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.DragonstoneAmulet",
                triggers: Triggers { op_inv: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Dummy" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::dummy::Dummy::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Dummy",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.ExitPortal" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::exit_portal::ExitPortal::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.ExitPortal",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.HalloweenCracker" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::halloween_cracker::HalloweenCracker::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.HalloweenCracker",
                triggers: Triggers { use_npc: Some(p.clone()), use_player: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Hopper" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::hopper::Hopper::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Hopper",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.LadyOfTheWaves" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::lady_of_the_waves::LadyOfTheWaves::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.LadyOfTheWaves",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.LeafyPalmTree" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::leafy_palm_tree::LeafyPalmTree::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.LeafyPalmTree",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.MagicGuildPortals" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::magic_guild_portals::MagicGuildPortals::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.MagicGuildPortals",
                triggers: Triggers { op_bound: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.MagicalPool" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::magical_pool::MagicalPool::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.MagicalPool",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.MagicalPoolCustom" => {
            let p =
                fastrsc_content_authentic_misc::plugins::authentic::misc::magical_pool_custom::MagicalPoolCustom::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.MagicalPoolCustom",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.MuddyChest" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::muddy_chest::MuddyChest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.MuddyChest",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Necromancer" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::necromancer::Necromancer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Necromancer",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Panning" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::panning::Panning::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Panning",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Pick" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::pick::Pick::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Pick",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.PickFromTree" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::pick_from_tree::PickFromTree::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.PickFromTree",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.RandomObjects" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::random_objects::RandomObjects::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.RandomObjects",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.SalarinTheTwistedMageAI" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::salarin_the_twisted_mage_ai::SalarinTheTwistedMageAI::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.SalarinTheTwistedMageAI",
                triggers: Triggers { spell_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.SewerValve" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::sewer_valve::SewerValve::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.SewerValve",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Sheep" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::sheep::Sheep::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Sheep",
                triggers: Triggers { use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.SinisterChest" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::sinister_chest::SinisterChest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.SinisterChest",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Sleeping" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::sleeping::Sleeping::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Sleeping",
                triggers: Triggers { op_inv: Some(p.clone()), op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.SpiritTrees" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::spirit_trees::SpiritTrees::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.SpiritTrees",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.StrangeBarrels" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::strange_barrels::StrangeBarrels::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.StrangeBarrels",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.misc.Zamorak" => {
            let p = fastrsc_content_authentic_misc::plugins::authentic::misc::zamorak::Zamorak::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.misc.Zamorak",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.Bankers" => {
            let p = fastrsc_content_common::plugins::authentic::npcs::bankers::Bankers::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.Bankers",
                triggers: Triggers {
                    op_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.Certer" => {
            let p = fastrsc_content_common::plugins::authentic::npcs::certer::Certer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.Certer",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.CraftingEquipmentShops" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::crafting_equipment_shops::CraftingEquipmentShops::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.CraftingEquipmentShops",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.GeneralStore" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::general_store::GeneralStore::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.GeneralStore",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.Man" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::man::Man::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.Man",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.MonkHealer" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::monk_healer::MonkHealer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.MonkHealer",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.Pirate" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::pirate::Pirate::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.Pirate",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.TaskPlugin" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::task_plugin::TaskPlugin::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.TaskPlugin",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.WeaponMaster" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::weapon_master::WeaponMaster::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.WeaponMaster",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.BorderGuard" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::border_guard::BorderGuard::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.BorderGuard",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.GemTrader" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::gem_trader::GemTrader::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.GemTrader",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.KebabSeller" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::kebab_seller::KebabSeller::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.KebabSeller",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.LouieLegs" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::louie_legs::LouieLegs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.LouieLegs",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.RanaelSkirt" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::ranael_skirt::RanaelSkirt::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.RanaelSkirt",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.ShantayPassNpcs" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::shantay_pass_npcs::ShantayPassNpcs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.ShantayPassNpcs",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.SilkTrader" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::silk_trader::SilkTrader::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.SilkTrader",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.Tanner" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::tanner::Tanner::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.Tanner",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.alkharid.ZekeScimitars" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::alkharid::zeke_scimitars::ZekeScimitars::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.alkharid.ZekeScimitars",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.ArdougneGeneralShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::ardougne_general_shop::ArdougneGeneralShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.ArdougneGeneralShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.BakerMerchant" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::baker_merchant::BakerMerchant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.BakerMerchant",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.BartenderFlyingHorseInn" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::bartender_flying_horse_inn::BartenderFlyingHorseInn::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.BartenderFlyingHorseInn",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.CaptainBarnaby" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::captain_barnaby::CaptainBarnaby::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.CaptainBarnaby",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.CombatGuards" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::combat_guards::CombatGuards::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.CombatGuards",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.DoctorOrbon" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::doctor_orbon::DoctorOrbon::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.DoctorOrbon",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.FurMerchant" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::fur_merchant::FurMerchant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.FurMerchant",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.GemMerchant" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::gem_merchant::GemMerchant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.GemMerchant",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.Gunnjorn" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::gunnjorn::Gunnjorn::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.Gunnjorn",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.KingLathasKeeper" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::king_lathas_keeper::KingLathasKeeper::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.KingLathasKeeper",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.SilkMerchant" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::silk_merchant::SilkMerchant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.SilkMerchant",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.SilverMerchant" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::silver_merchant::SilverMerchant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.SilverMerchant",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.SpiceMerchant" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::spice_merchant::SpiceMerchant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.SpiceMerchant",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.east.Zenesha" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::east::zenesha::Zenesha::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.east.Zenesha",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.west.Chadwell" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::west::chadwell::Chadwell::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.west.Chadwell",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.west.Citizens" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::west::citizens::Citizens::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.west.Citizens",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.west.Civillians" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::west::civillians::Civillians::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.west.Civillians",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.west.DarkMage" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::west::dark_mage::DarkMage::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.west.DarkMage",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.west.Mourner" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::west::mourner::Mourner::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.west.Mourner",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.ardougne.west.SpiritOfScorpius" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::ardougne::west::spirit_of_scorpius::SpiritOfScorpius::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.ardougne.west.SpiritOfScorpius",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.barbarian.Barbarians" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::barbarian::barbarians::Barbarians::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.barbarian.Barbarians",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.barbarian.Oracle" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::barbarian::oracle::Oracle::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.barbarian.Oracle",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.barbarian.PeksaHelmets" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::barbarian::peksa_helmets::PeksaHelmets::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.barbarian.PeksaHelmets",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.brimhaven.AlfonseTheWaiter" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::brimhaven::alfonse_the_waiter::AlfonseTheWaiter::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.brimhaven.AlfonseTheWaiter",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.brimhaven.BoatFromBrimhaven" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::brimhaven::boat_from_brimhaven::BoatFromBrimhaven::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.brimhaven.BoatFromBrimhaven",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.brimhaven.BrimHavenBartender" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::brimhaven::brim_haven_bartender::BrimHavenBartender::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.brimhaven.BrimHavenBartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.brimhaven.CharlieTheCook" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::brimhaven::charlie_the_cook::CharlieTheCook::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.brimhaven.CharlieTheCook",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.brimhaven.DavonShop" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::brimhaven::davon_shop::DavonShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.brimhaven.DavonShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.catherby.ArheinGeneralShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::catherby::arhein_general_shop::ArheinGeneralShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.catherby.ArheinGeneralShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.catherby.CandleMakerShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::catherby::candle_maker_shop::CandleMakerShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.catherby.CandleMakerShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.catherby.Chef" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::catherby::chef::Chef::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.catherby.Chef",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.catherby.HarrysFishingShack" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::catherby::harrys_fishing_shack::HarrysFishingShack::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.catherby.HarrysFishingShack",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.catherby.HicktonArcheryShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::catherby::hickton_archery_shop::HicktonArcheryShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.catherby.HicktonArcheryShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.draynor.Aggie" => {
            let p = fastrsc_content_common::plugins::authentic::npcs::draynor::aggie::Aggie::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.draynor.Aggie",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.draynor.Ned" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::draynor::ned::Ned::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.draynor.Ned",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.dwarvenmine.Boot" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::dwarvenmine::boot::Boot::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.dwarvenmine.Boot",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.dwarvenmine.Drogo" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::dwarvenmine::drogo::Drogo::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.dwarvenmine.Drogo",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.dwarvenmine.NurmofPickaxe" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::dwarvenmine::nurmof_pickaxe::NurmofPickaxe::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.dwarvenmine.NurmofPickaxe",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.dwarvenmine.Thordur" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::dwarvenmine::thordur::Thordur::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.dwarvenmine.Thordur",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.edgeville.BrotherJered" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::edgeville::brother_jered::BrotherJered::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.edgeville.BrotherJered",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.edgeville.OziachsRunePlateShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::edgeville::oziachs_rune_plate_shop::OziachsRunePlateShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.edgeville.OziachsRunePlateShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.entrana.FrincosVialShopEntrana" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::entrana::frincos_vial_shop_entrana::FrincosVialShopEntrana::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.entrana.FrincosVialShopEntrana",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.entrana.HighPriestOfEntrana" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::entrana::high_priest_of_entrana::HighPriestOfEntrana::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.entrana.HighPriestOfEntrana",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.entrana.Silicius" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::entrana::silicius::Silicius::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.entrana.Silicius",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.Barmaid" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::falador::barmaid::Barmaid::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.Barmaid",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.CassieShields" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::falador::cassie_shields::CassieShields::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.CassieShields",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.FlynnMaces" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::falador::flynn_maces::FlynnMaces::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.FlynnMaces",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.HerquinGems" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::falador::herquin_gems::HerquinGems::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.HerquinGems",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.MakeOverMage" => {
            let p = fastrsc_content_common::plugins::authentic::npcs::falador::make_over_mage::MakeOverMage::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.MakeOverMage",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.WaynesChains" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::falador::waynes_chains::WaynesChains::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.WaynesChains",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.falador.WysonTheGardener" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::falador::wyson_the_gardener::WysonTheGardener::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.falador.WysonTheGardener",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.gnomevillage.BolkoyGeneralStore" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::gnomevillage::bolkoy_general_store::BolkoyGeneralStore::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.gnomevillage.BolkoyGeneralStore",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.BlurberryBarman" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::blurberry_barman::BlurberryBarman::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.BlurberryBarman",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.Brimstail" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::brimstail::Brimstail::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.Brimstail",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.GnomeWaiter" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::gnome_waiter::GnomeWaiter::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.GnomeWaiter",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.Gnomes" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::gnomes::Gnomes::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.Gnomes",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.Gulluck" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::gulluck::Gulluck::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.Gulluck",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.HeckelFunchGroceries" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::heckel_funch_groceries::HeckelFunchGroceries::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.HeckelFunchGroceries",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.HudoGlenfadGroceries" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::hudo_glenfad_groceries::HudoGlenfadGroceries::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.HudoGlenfadGroceries",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.Rometti" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::rometti::Rometti::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.Rometti",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.grandtree.Trainers" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::grandtree::trainers::Trainers::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.grandtree.Trainers",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.gutanoth.GrudsHerblawStall" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::gutanoth::gruds_herblaw_stall::GrudsHerblawStall::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.gutanoth.GrudsHerblawStall",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.gutanoth.OgreTrader" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::gutanoth::ogre_trader::OgreTrader::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.gutanoth.OgreTrader",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.hemenster.FishingGuildShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::hemenster::fishing_guild_shop::FishingGuildShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.hemenster.FishingGuildShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.karamja.BoatFromKaramja" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::karamja::boat_from_karamja::BoatFromKaramja::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.karamja.BoatFromKaramja",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.karamja.ZamboRum" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::karamja::zambo_rum::ZamboRum::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.karamja.ZamboRum",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.khazard.Docky" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::khazard::docky::Docky::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.khazard.Docky",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.khazard.FishingTrawlerGeneralStore" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::khazard::fishing_trawler_general_store::FishingTrawlerGeneralStore::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.khazard.FishingTrawlerGeneralStore",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.khazard.KhazardBartender" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::khazard::khazard_bartender::KhazardBartender::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.khazard.KhazardBartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lostcity.FairyLunderwin" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lostcity::fairy_lunderwin::FairyLunderwin::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lostcity.FairyLunderwin",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lostcity.FairyQueen" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::lostcity::fairy_queen::FairyQueen::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lostcity.FairyQueen",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lostcity.Irksol" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lostcity::irksol::Irksol::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lostcity.Irksol",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lostcity.Jakut" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lostcity::jakut::Jakut::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lostcity.Jakut",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lumbridge.BobsAxes" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lumbridge::bobs_axes::BobsAxes::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lumbridge.BobsAxes",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lumbridge.DukeOfLumbridge" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lumbridge::duke_of_lumbridge::DukeOfLumbridge::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lumbridge.DukeOfLumbridge",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lumbridge.Hans" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lumbridge::hans::Hans::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lumbridge.Hans",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lumbridge.Priest" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lumbridge::priest::Priest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lumbridge.Priest",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.lumbridge.Urhney" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::lumbridge::urhney::Urhney::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.lumbridge.Urhney",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.Bartender" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::bartender::Bartender::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.Bartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.BettysMagicEmporium" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::bettys_magic_emporium::BettysMagicEmporium::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.BettysMagicEmporium",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.BriansBattleAxes" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::brians_battle_axes::BriansBattleAxes::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.BriansBattleAxes",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.GerrantsFishingGear" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::gerrants_fishing_gear::GerrantsFishingGear::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.GerrantsFishingGear",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.GrumsGoldShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::grums_gold_shop::GrumsGoldShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.GrumsGoldShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.Klarense" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::klarense::Klarense::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.Klarense",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.MonkOfEntrana" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::monk_of_entrana::MonkOfEntrana::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.MonkOfEntrana",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.NedInShip" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::ned_in_ship::NedInShip::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.NedInShip",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.PortSarimSailor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::port_sarim_sailor::PortSarimSailor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.PortSarimSailor",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.WormBrain" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::worm_brain::WormBrain::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.WormBrain",
                triggers: Triggers { op_bound: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.portsarim.WydinsGrocery" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::portsarim::wydins_grocery::WydinsGrocery::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.portsarim.WydinsGrocery",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.rimmington.MasterCrafter" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::rimmington::master_crafter::MasterCrafter::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.rimmington.MasterCrafter",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.seers.BrotherGalahad" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::seers::brother_galahad::BrotherGalahad::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.seers.BrotherGalahad",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.seers.SeersBartender" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::seers::seers_bartender::SeersBartender::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.seers.SeersBartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.seers.Stankers" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::seers::stankers::Stankers::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.seers.Stankers",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.CartDriver" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::cart_driver::CartDriver::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.CartDriver",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Fernahei" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::fernahei::Fernahei::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Fernahei",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Jiminua" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::jiminua::Jiminua::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Jiminua",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.JungleForester" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::jungle_forester::JungleForester::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.JungleForester",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Kaleb" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::kaleb::Kaleb::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Kaleb",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Obli" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::obli::Obli::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Obli",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Serevel" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::serevel::Serevel::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Serevel",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Yanni" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::yanni::Yanni::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Yanni",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.shilo.Yohnus" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::shilo::yohnus::Yohnus::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.shilo.Yohnus",
                triggers: Triggers { op_bound: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.taverly.GaiusTwoHandlerShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::taverly::gaius_two_handler_shop::GaiusTwoHandlerShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.taverly.GaiusTwoHandlerShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.taverly.HelemosShop" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::taverly::helemos_shop::HelemosShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.taverly.HelemosShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.taverly.JatixHerblawShop" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::taverly::jatix_herblaw_shop::JatixHerblawShop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.taverly.JatixHerblawShop",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.taverly.Lady" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::taverly::lady::Lady::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.taverly.Lady",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.BankAssistant" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::bank_assistant::BankAssistant::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.BankAssistant",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.CombatInstructor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::combat_instructor::CombatInstructor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.CombatInstructor",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.CommunityInstructor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::community_instructor::CommunityInstructor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.CommunityInstructor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.ControlsGuide" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::controls_guide::ControlsGuide::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.ControlsGuide",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.CookingInstructor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::cooking_instructor::CookingInstructor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.CookingInstructor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.FatigueExpert" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::fatigue_expert::FatigueExpert::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.FatigueExpert",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.FinancialAdvisor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::financial_advisor::FinancialAdvisor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.FinancialAdvisor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.FishingInstructor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::fishing_instructor::FishingInstructor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.FishingInstructor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.Guide" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::guide::Guide::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.Guide",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.IronMan" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::iron_man::IronMan::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.IronMan",
                triggers: Triggers {
                    op_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.MagicInstructor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::magic_instructor::MagicInstructor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.MagicInstructor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.MiningInstructor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::mining_instructor::MiningInstructor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.MiningInstructor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.QuestAdvisor" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::quest_advisor::QuestAdvisor::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.QuestAdvisor",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.WildernessGuide" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::wilderness_guide::WildernessGuide::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.WildernessGuide",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.tutorial.boatman" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::tutorial::boatman::boatman::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.tutorial.boatman",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Apothecary" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::apothecary::Apothecary::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Apothecary",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.AuburysRunes" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::auburys_runes::AuburysRunes::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.AuburysRunes",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Auctioneers" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::auctioneers::Auctioneers::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Auctioneers",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Baraek" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::baraek::Baraek::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Baraek",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Bartender" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::bartender::Bartender::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Bartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Curator" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::curator::Curator::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Curator",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.DancingDonkeyInnBartender" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::dancing_donkey_inn_bartender::DancingDonkeyInnBartender::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.DancingDonkeyInnBartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Guildmaster" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::guildmaster::Guildmaster::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Guildmaster",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.HeadChef" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::head_chef::HeadChef::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.HeadChef",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.HorvikTheArmourer" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::horvik_the_armourer::HorvikTheArmourer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.HorvikTheArmourer",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.JollyBoarInnBartender" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::jolly_boar_inn_bartender::JollyBoarInnBartender::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.JollyBoarInnBartender",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.King" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::king::King::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.King",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.LowesArchery" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::lowes_archery::LowesArchery::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.LowesArchery",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.ManPhoenix" => {
            let p = fastrsc_content_common::plugins::authentic::npcs::varrock::man_phoenix::ManPhoenix::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.ManPhoenix",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Reldo" => {
            let p = fastrsc_content_common::plugins::authentic::npcs::varrock::reldo::Reldo::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Reldo",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Scavvo" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::scavvo::Scavvo::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Scavvo",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Tailor" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::tailor::Tailor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Tailor",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.TeaSeller" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::tea_seller::TeaSeller::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.TeaSeller",
                triggers: Triggers {
                    op_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.ThessaliasClothes" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::thessalias_clothes::ThessaliasClothes::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.ThessaliasClothes",
                triggers: Triggers {
                    op_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Thrander" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::thrander::Thrander::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Thrander",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Tramp" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::tramp::Tramp::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Tramp",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.Valaine" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::valaine::Valaine::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.Valaine",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.VarrockSwords" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::varrock_swords::VarrockSwords::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.VarrockSwords",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.varrock.ZaffsStaffs" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::varrock::zaffs_staffs::ZaffsStaffs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.varrock.ZaffsStaffs",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.wilderness.banditcamp.FatTony" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::wilderness::banditcamp::fat_tony::FatTony::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.wilderness.banditcamp.FatTony",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.wilderness.banditcamp.Noterazzo" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::wilderness::banditcamp::noterazzo::Noterazzo::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.wilderness.banditcamp.Noterazzo",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.BartenderDragonInn" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::bartender_dragon_inn::BartenderDragonInn::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.BartenderDragonInn",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.ColonelRadick" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::colonel_radick::ColonelRadick::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.ColonelRadick",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.Frenita" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::frenita::Frenita::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.Frenita",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.HeadWizard" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::head_wizard::HeadWizard::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.HeadWizard",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.MagicStoreOwner" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::magic_store_owner::MagicStoreOwner::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.MagicStoreOwner",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.SidneySmith" => {
            let p =
                fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::sidney_smith::SidneySmith::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.SidneySmith",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.SigbertTheAdventurer" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::sigbert_the_adventurer::SigbertTheAdventurer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.SigbertTheAdventurer",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.npcs.yanille.WizardFrumscone" => {
            let p = fastrsc_content_authentic_npcs::plugins::authentic::npcs::yanille::wizard_frumscone::WizardFrumscone::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.npcs.yanille.WizardFrumscone",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.BlackKnightsFortress" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::black_knights_fortress::BlackKnightsFortress::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.BlackKnightsFortress",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.CooksAssistant" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::cooks_assistant::CooksAssistant::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.CooksAssistant",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.DemonSlayer" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::demon_slayer::DemonSlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.DemonSlayer",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.Dorics" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::dorics::Dorics::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.Dorics",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.DragonSlayer" => {
            let p = fastrsc_content_common::plugins::authentic::quests::free::dragon_slayer::DragonSlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.DragonSlayer",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.ErnestTheChicken" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::ernest_the_chicken::ErnestTheChicken::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.ErnestTheChicken",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.GoblinDiplomacy" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::goblin_diplomacy::GoblinDiplomacy::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.GoblinDiplomacy",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.ImpCatcher" => {
            let p =
                fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::imp_catcher::ImpCatcher::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.ImpCatcher",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.KnightsSword" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::knights_sword::KnightsSword::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.KnightsSword",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.PiratesTreasure" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::pirates_treasure::PiratesTreasure::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.PiratesTreasure",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.PrinceAliRescue" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::prince_ali_rescue::PrinceAliRescue::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.PrinceAliRescue",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.RomeoAndJuliet" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::romeo_and_juliet::RomeoAndJuliet::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.RomeoAndJuliet",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.SheepShearer" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::sheep_shearer::SheepShearer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.SheepShearer",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.ShieldOfArrav" => {
            let p = fastrsc_content_common::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.ShieldOfArrav",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.TheRestlessGhost" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::the_restless_ghost::TheRestlessGhost::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.TheRestlessGhost",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.VampireSlayer" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::vampire_slayer::VampireSlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.VampireSlayer",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.free.WitchesPotion" => {
            let p = fastrsc_content_authentic_quests_free::plugins::authentic::quests::free::witches_potion::WitchesPotion::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.free.WitchesPotion",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.BioHazard" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::bio_hazard::BioHazard::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.BioHazard",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.ClockTower" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::clock_tower::ClockTower::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.ClockTower",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_obj: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.DruidicRitual" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::druidic_ritual::DruidicRitual::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.DruidicRitual",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.DwarfCannon" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::dwarf_cannon::DwarfCannon::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.DwarfCannon",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.FamilyCrest" => {
            let p = fastrsc_content_common::plugins::authentic::quests::members::family_crest::FamilyCrest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.FamilyCrest",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.FightArena" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::fight_arena::FightArena::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.FightArena",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.FishingContest" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::fishing_contest::FishingContest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.FishingContest",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.GertrudesCat" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::gertrudes_cat::GertrudesCat::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.GertrudesCat",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_obj: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.HazeelCult" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::hazeel_cult::HazeelCult::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.HazeelCult",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.HerosQuest" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::heros_quest::HerosQuest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.HerosQuest",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.Jungle_Potion" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::jungle_potion::Jungle_Potion::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.Jungle_Potion",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.LostCity" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::lost_city::LostCity::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.LostCity",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.MerlinsCrystal" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::merlins_crystal::MerlinsCrystal::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.MerlinsCrystal",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.MonksFriend" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::monks_friend::MonksFriend::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.MonksFriend",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.MurderMystery" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::murder_mystery::MurderMystery::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.MurderMystery",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.Observatory" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::observatory::Observatory::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.Observatory",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.PlagueCity" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::plague_city::PlagueCity::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.PlagueCity",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.ScorpionCatcher" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::scorpion_catcher::ScorpionCatcher::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.ScorpionCatcher",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.SeaSlug" => {
            let p =
                fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::sea_slug::SeaSlug::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.SeaSlug",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::sheep_herder::SheepHerder::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.SheepHerder",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.TempleOfIkov" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::temple_of_ikov::TempleOfIkov::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.TempleOfIkov",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.TheHolyGrail" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::the_holy_grail::TheHolyGrail::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.TheHolyGrail",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.TreeGnomeVillage" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::tree_gnome_village::TreeGnomeVillage::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.TreeGnomeVillage",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.TribalTotem" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::tribal_totem::TribalTotem::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.TribalTotem",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.Waterfall_Quest" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::waterfall_quest::Waterfall_Quest::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.Waterfall_Quest",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.WitchesHouse" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::witches_house::WitchesHouse::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.WitchesHouse",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    drop_obj: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteDigAreas" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_dig_areas::DigsiteDigAreas::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteDigAreas",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteExaminer" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_examiner::DigsiteExaminer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteExaminer",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteExpert" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_expert::DigsiteExpert::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteExpert",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteGuide" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_guide::DigsiteGuide::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteGuide",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteMiscs" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_miscs::DigsiteMiscs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteMiscs",
                triggers: Triggers { drop_obj: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteObjects" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_objects::DigsiteObjects::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteObjects",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteStudents" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_students::DigsiteStudents::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteStudents",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteWinch" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_winch::DigsiteWinch::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteWinch",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteWorkman" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::digsite::digsite_workman::DigsiteWorkman::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.digsite.DigsiteWorkman",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.grandtree.GnomeGlider" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::grandtree::gnome_glider::GnomeGlider::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.grandtree.GnomeGlider",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: Some(p.clone()),
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.grandtree.GrandTree" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::grandtree::grand_tree::GrandTree::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.grandtree.GrandTree",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestBullRoarer" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::mechanism::legends_quest_bull_roarer::LegendsQuestBullRoarer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestBullRoarer",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestHolyWater" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::mechanism::legends_quest_holy_water::LegendsQuestHolyWater::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestHolyWater",
                triggers: Triggers { op_inv: Some(p.clone()), use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestInvAction" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::mechanism::legends_quest_inv_action::LegendsQuestInvAction::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestInvAction",
                triggers: Triggers { op_inv: Some(p.clone()), use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestMapJungle" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::mechanism::legends_quest_map_jungle::LegendsQuestMapJungle::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestMapJungle",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestOnDrop" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::mechanism::legends_quest_on_drop::LegendsQuestOnDrop::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestOnDrop",
                triggers: Triggers { drop_obj: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestEchnedZekin" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_echned_zekin::LegendsQuestEchnedZekin::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestEchnedZekin",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestGuildGuard" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_guild_guard::LegendsQuestGuildGuard::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestGuildGuard",
                triggers: Triggers { op_loc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestGujuo" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_gujuo::LegendsQuestGujuo::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestGujuo",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestIrvigSenay" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_irvig_senay::LegendsQuestIrvigSenay::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestIrvigSenay",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    escape_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestNezikchened" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_nezikchened::LegendsQuestNezikchened::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestNezikchened",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    escape_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestRanalphDevere" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_ranalph_devere::LegendsQuestRanalphDevere::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestRanalphDevere",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    escape_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestSanTojalon" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_san_tojalon::LegendsQuestSanTojalon::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestSanTojalon",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    escape_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestSirRadimusErkle" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_sir_radimus_erkle::LegendsQuestSirRadimusErkle::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestSirRadimusErkle",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestUngadulu" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_ungadulu::LegendsQuestUngadulu::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestUngadulu",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    escape_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestViyeldi" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_viyeldi::LegendsQuestViyeldi::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestViyeldi",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.shop.Fionella" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::shop::fionella::Fionella::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.shop.Fionella",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.shop.SiegfriedErkel" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::npcs::shop::siegfried_erkel::SiegfriedErkel::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.shop.SiegfriedErkel",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestCaveAgility" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::obstacles::legends_quest_cave_agility::LegendsQuestCaveAgility::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestCaveAgility",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestDarkMetalGate" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::obstacles::legends_quest_dark_metal_gate::LegendsQuestDarkMetalGate::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestDarkMetalGate",
                triggers: Triggers { op_loc: Some(p.clone()), spell_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::obstacles::legends_quest_game_objects::LegendsQuestGameObjects::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGates" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::obstacles::legends_quest_gates::LegendsQuestGates::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGates",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestWallObjects" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::legendsquest::obstacles::legends_quest_wall_objects::LegendsQuestWallObjects::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestWallObjects",
                triggers: Triggers { op_bound: Some(p.clone()), use_bound: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageMosolRei" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::shilovillage::shilo_village_mosol_rei::ShiloVillageMosolRei::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageMosolRei",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageNazastarool" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::shilovillage::shilo_village_nazastarool::ShiloVillageNazastarool::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageNazastarool",
                triggers: Triggers {
                    escape_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageObjects" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::shilovillage::shilo_village_objects::ShiloVillageObjects::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageObjects",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: Some(p.clone()),
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageTombDolmen" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::shilovillage::shilo_village_tomb_dolmen::ShiloVillageTombDolmen::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageTombDolmen",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageTrufitusInvUse" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::shilovillage::shilo_village_trufitus_inv_use::ShiloVillageTrufitusInvUse::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageTrufitusInvUse",
                triggers: Triggers { use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageUtils" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::shilovillage::shilo_village_utils::ShiloVillageUtils::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.shilovillage.ShiloVillageUtils",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap" => {
            let p = fastrsc_content_common::plugins::authentic::quests::members::touristtrap::tourist_trap::TouristTrap::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    player_range_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.Tourist_Trap_Mechanism" => {
            let p = fastrsc_content_common::plugins::authentic::quests::members::touristtrap::tourist_trap_mechanism::Tourist_Trap_Mechanism::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.touristtrap.Tourist_Trap_Mechanism",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    remove_obj: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.mechanism.UndergroundPassMechanismMap1" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::mechanism::underground_pass_mechanism_map1::UndergroundPassMechanismMap1::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.mechanism.UndergroundPassMechanismMap1",
                triggers: Triggers { use_inv: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.mechanism.UndergroundPassMechanismMap2" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::mechanism::underground_pass_mechanism_map2::UndergroundPassMechanismMap2::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.mechanism.UndergroundPassMechanismMap2",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassDemons" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_demons::UndergroundPassDemons::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassDemons",
                triggers: Triggers { kill_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassDwarfs" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_dwarfs::UndergroundPassDwarfs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassDwarfs",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassIban" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_iban::UndergroundPassIban::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassIban",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassIbanDisciple" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_iban_disciple::UndergroundPassIbanDisciple::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassIbanDisciple",
                triggers: Triggers { kill_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassKalrag" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_kalrag::UndergroundPassKalrag::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassKalrag",
                triggers: Triggers { kill_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassKardiaTheWitch" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_kardia_the_witch::UndergroundPassKardiaTheWitch::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassKardiaTheWitch",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassKoftik" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_koftik::UndergroundPassKoftik::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassKoftik",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassPaladin" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_paladin::UndergroundPassPaladin::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassPaladin",
                triggers: Triggers { kill_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassSlaves" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_slaves::UndergroundPassSlaves::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs.UndergroundPassSlaves",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassAgilityObstacles" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_agility_obstacles::UndergroundPassAgilityObstacles::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassAgilityObstacles",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassDungeonFloor" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_dungeon_floor::UndergroundPassDungeonFloor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassDungeonFloor",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap1" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_obstacles_map1::UndergroundPassObstaclesMap1::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap1",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap2" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_obstacles_map2::UndergroundPassObstaclesMap2::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap2",
                triggers: Triggers { op_bound: Some(p.clone()), op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap3" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_obstacles_map3::UndergroundPassObstaclesMap3::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap3",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassOrbs" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_orbs::UndergroundPassOrbs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassOrbs",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: Some(p.clone()),
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassPuzzle" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_puzzle::UndergroundPassPuzzle::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassPuzzle",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: Some(p.clone()),
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassSmearDollOfIban" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_smear_doll_of_iban::UndergroundPassSmearDollOfIban::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassSmearDollOfIban",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassWell" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_well::UndergroundPassWell::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassWell",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerDialogues" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::watchtower::watch_tower_dialogues::WatchTowerDialogues::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerDialogues",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerGateObstacles" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::watchtower::watch_tower_gate_obstacles::WatchTowerGateObstacles::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerGateObstacles",
                triggers: Triggers { op_loc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerGorad" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::watchtower::watch_tower_gorad::WatchTowerGorad::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerGorad",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerMechanism" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::watchtower::watch_tower_mechanism::WatchTowerMechanism::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerMechanism",
                triggers: Triggers {
                    take_obj: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerObstacles" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::watchtower::watch_tower_obstacles::WatchTowerObstacles::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerObstacles",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerShaman" => {
            let p = fastrsc_content_authentic_quests_members::plugins::authentic::quests::members::watchtower::watch_tower_shaman::WatchTowerShaman::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.quests.members.watchtower.WatchTowerShaman",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.agility.AgilityShortcuts" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::agility::agility_shortcuts::AgilityShortcuts::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.agility.AgilityShortcuts",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: Some(p.clone()),
            }
        }
        "fastrsc.content.plugins.authentic.skills.agility.AgilityUtils" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::agility::agility_utils::AgilityUtils::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.agility.AgilityUtils",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.agility.BarbarianAgilityCourse" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::agility::barbarian_agility_course::BarbarianAgilityCourse::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.agility.BarbarianAgilityCourse",
                triggers: Triggers { op_bound: Some(p.clone()), op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.agility.GnomeAgilityCourse" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::agility::gnome_agility_course::GnomeAgilityCourse::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.agility.GnomeAgilityCourse",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.agility.WildernessAgilityCourse" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::agility::wilderness_agility_course::WildernessAgilityCourse::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.agility.WildernessAgilityCourse",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: Some(p.clone()),
            }
        }
        "fastrsc.content.plugins.authentic.skills.cooking.InvCooking" => {
            let p =
                fastrsc_content_authentic_skills::plugins::authentic::skills::cooking::inv_cooking::InvCooking::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.cooking.InvCooking",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.cooking.ObjectCooking" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::cooking::object_cooking::ObjectCooking::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.cooking.ObjectCooking",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.crafting.BattlestaffCrafting" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::crafting::battlestaff_crafting::BattlestaffCrafting::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.crafting.BattlestaffCrafting",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.crafting.Crafting" => {
            let p =
                fastrsc_content_authentic_skills::plugins::authentic::skills::crafting::crafting::Crafting::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.crafting.Crafting",
                triggers: Triggers { use_inv: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.firemaking.Firemaking" => {
            let p = fastrsc_content_common::plugins::authentic::skills::firemaking::firemaking::Firemaking::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.firemaking.Firemaking",
                triggers: Triggers { use_inv: Some(p.clone()), use_obj: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.fishing.Fishing" => {
            let p = fastrsc_content_common::plugins::authentic::skills::fishing::fishing::Fishing::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.fishing.Fishing",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.fletching.Fletching" => {
            let p =
                fastrsc_content_authentic_skills::plugins::authentic::skills::fletching::fletching::Fletching::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.fletching.Fletching",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.herblaw.Herblaw" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::herblaw::herblaw::Herblaw::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.herblaw.Herblaw",
                triggers: Triggers { op_inv: Some(p.clone()), use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.mining.GemMining" => {
            let p =
                fastrsc_content_authentic_skills::plugins::authentic::skills::mining::gem_mining::GemMining::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.mining.GemMining",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.mining.Mining" => {
            let p = fastrsc_content_common::plugins::authentic::skills::mining::mining::Mining::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.mining.Mining",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.prayer.Prayer" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::prayer::prayer::Prayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.prayer.Prayer",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.smithing.Smelting" => {
            let p =
                fastrsc_content_authentic_skills::plugins::authentic::skills::smithing::smelting::Smelting::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.smithing.Smelting",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.smithing.Smithing" => {
            let p =
                fastrsc_content_authentic_skills::plugins::authentic::skills::smithing::smithing::Smithing::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.smithing.Smithing",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.thieving.Thieving" => {
            let p = fastrsc_content_common::plugins::authentic::skills::thieving::thieving::Thieving::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.thieving.Thieving",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    op_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.woodcutting.WoodcutJungle" => {
            let p = fastrsc_content_authentic_skills::plugins::authentic::skills::woodcutting::woodcut_jungle::WoodcutJungle::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.woodcutting.WoodcutJungle",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    op_loc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.authentic.skills.woodcutting.Woodcutting" => {
            let p = fastrsc_content_common::plugins::authentic::skills::woodcutting::woodcutting::Woodcutting::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.authentic.skills.woodcutting.Woodcutting",
                triggers: Triggers { op_loc: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.CombinePotions" => {
            let p = fastrsc_content_custom::plugins::custom::itemactions::combine_potions::CombinePotions::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.CombinePotions",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.CustomInvUseOnItem" => {
            let p =
                fastrsc_content_custom::plugins::custom::itemactions::custom_inv_use_on_item::CustomInvUseOnItem::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.CustomInvUseOnItem",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.GlassMilk" => {
            let p = fastrsc_content_custom::plugins::custom::itemactions::glass_milk::GlassMilk::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.GlassMilk",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.ItemDurability" => {
            let p = fastrsc_content_custom::plugins::custom::itemactions::item_durability::ItemDurability::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.ItemDurability",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.LeatherTanning" => {
            let p = fastrsc_content_custom::plugins::custom::itemactions::leather_tanning::LeatherTanning::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.LeatherTanning",
                triggers: Triggers { use_inv: Some(p.clone()), use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.RunecraftPotion" => {
            let p = fastrsc_content_common::plugins::custom::itemactions::runecraft_potion::RunecraftPotion::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.RunecraftPotion",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.SaradominPotion" => {
            let p = fastrsc_content_custom::plugins::custom::itemactions::saradomin_potion::SaradominPotion::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.SaradominPotion",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.itemactions.pets.BabyBlueDragonCrystal" => {
            let p = fastrsc_content_custom::plugins::custom::itemactions::pets::baby_blue_dragon_crystal::BabyBlueDragonCrystal::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.itemactions.pets.BabyBlueDragonCrystal",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.ABoneToPick" => {
            let p = fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.ABoneToPick",
                triggers: Triggers {
                    kill_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    timed_event: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.ALumbridgeCarol" => {
            let p = fastrsc_content_common::plugins::custom::minigames::a_lumbridge_carol::ALumbridgeCarol::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.ALumbridgeCarol",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.ArmyOfObscurity" => {
            let p = fastrsc_content_common::plugins::custom::minigames::army_of_obscurity::ArmyOfObscurity::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.ArmyOfObscurity",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.CombatOdyssey" => {
            let p = fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.CombatOdyssey",
                triggers: Triggers {
                    drop_obj: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    op_inv: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    use_player: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.DwarfRescue" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::dwarf_rescue::DwarfRescue::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.DwarfRescue",
                triggers: Triggers { op_inv: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.Santa" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::santa::Santa::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.Santa",
                triggers: Triggers { talk_npc: Some(p.clone()), use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.estersbunnies.Bunny" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::estersbunnies::bunny::Bunny::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.estersbunnies.Bunny",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.estersbunnies.Duck" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::estersbunnies::duck::Duck::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.estersbunnies.Duck",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.estersbunnies.Ester" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::estersbunnies::ester::Ester::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.estersbunnies.Ester",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.micetomeetyou.Death" => {
            let p = fastrsc_content_common::plugins::custom::minigames::micetomeetyou::death::Death::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.micetomeetyou.Death",
                triggers: Triggers {
                    op_bound: Some(p.clone()),
                    take_obj: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    use_bound: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.micetomeetyou.EakTheMouse" => {
            let p =
                fastrsc_content_custom::plugins::custom::minigames::micetomeetyou::eak_the_mouse::EakTheMouse::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.micetomeetyou.EakTheMouse",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    use_obj: Some(p.clone()),
                    use_player: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.micetomeetyou.MiceQuestStates" => {
            let p = fastrsc_content_common::plugins::custom::minigames::micetomeetyou::mice_quest_states::MiceQuestStates::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.micetomeetyou.MiceQuestStates",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.mumsassistant.Mum" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::mumsassistant::mum::Mum::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.mumsassistant.Mum",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: Some(p.clone()),
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.pets.AceArcher" => {
            let p = fastrsc_content_custom::plugins::custom::minigames::pets::ace_archer::AceArcher::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.pets.AceArcher",
                triggers: Triggers { use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.minigames.pets.BabyBlueDragon" => {
            let p =
                fastrsc_content_custom::plugins::custom::minigames::pets::baby_blue_dragon::BabyBlueDragon::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.minigames.pets.BabyBlueDragon",
                triggers: Triggers { use_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.AgilityCape" => {
            let p = fastrsc_content_custom::plugins::custom::misc::agility_cape::AgilityCape::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.AgilityCape",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.CraftingCape" => {
            let p = fastrsc_content_custom::plugins::custom::misc::crafting_cape::CraftingCape::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.CraftingCape",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.EnchantDragonstoneJewellery" => {
            let p = fastrsc_content_custom::plugins::custom::misc::enchant_dragonstone_jewellery::EnchantDragonstoneJewellery::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.EnchantDragonstoneJewellery",
                triggers: Triggers { spell_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.FiremakingCape" => {
            let p = fastrsc_content_custom::plugins::custom::misc::firemaking_cape::FiremakingCape::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.FiremakingCape",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.FishingCape" => {
            let p = fastrsc_content_custom::plugins::custom::misc::fishing_cape::FishingCape::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.FishingCape",
                triggers: Triggers { op_inv: Some(p.clone()), use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.Fluffs" => {
            let p = fastrsc_content_custom::plugins::custom::misc::fluffs::Fluffs::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.Fluffs",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    use_player: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.GrapeEmpowerment" => {
            let p = fastrsc_content_custom::plugins::custom::misc::grape_empowerment::GrapeEmpowerment::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.GrapeEmpowerment",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.LeatherVestCrafting" => {
            let p = fastrsc_content_custom::plugins::custom::misc::peeling_the_onion_items::leather_vest_crafting::LeatherVestCrafting::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.LeatherVestCrafting",
                triggers: Triggers { use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.MakeoverWaiver" => {
            let p = fastrsc_content_custom::plugins::custom::misc::peeling_the_onion_items::makeover_waiver::MakeoverWaiver::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.MakeoverWaiver",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.OgreRecipes" => {
            let p =
                fastrsc_content_custom::plugins::custom::misc::peeling_the_onion_items::ogre_recipes::OgreRecipes::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.OgreRecipes",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.YellowgreenClay" => {
            let p = fastrsc_content_custom::plugins::custom::misc::peeling_the_onion_items::yellowgreen_clay::YellowgreenClay::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.PeelingTheOnionItems.YellowgreenClay",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.Present" => {
            let p = fastrsc_content_custom::plugins::custom::misc::present::Present::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.Present",
                triggers: Triggers { op_inv: Some(p.clone()), use_player: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.ResetCrystal" => {
            let p = fastrsc_content_custom::plugins::custom::misc::reset_crystal::ResetCrystal::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.ResetCrystal",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.SetBank" => {
            let p = fastrsc_content_custom::plugins::custom::misc::set_bank::SetBank::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.SetBank",
                triggers: Triggers { command: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.Superchisel" => {
            let p = fastrsc_content_custom::plugins::custom::misc::superchisel::Superchisel::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.Superchisel",
                triggers: Triggers {
                    op_inv: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.TeleportStone" => {
            let p = fastrsc_content_custom::plugins::custom::misc::teleport_stone::TeleportStone::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.TeleportStone",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.WoodcuttingGuild" => {
            let p = fastrsc_content_common::plugins::custom::misc::woodcutting_guild::WoodcuttingGuild::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.WoodcuttingGuild",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.misc.Yoyo" => {
            let p = fastrsc_content_custom::plugins::custom::misc::yoyo::Yoyo::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.misc.Yoyo",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.AuburysRunesOpenPk" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::auburys_runes_open_pk::AuburysRunesOpenPk::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.AuburysRunesOpenPk",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.CustomCerter" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::custom_certer::CustomCerter::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.CustomCerter",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.Gardener" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::gardener::Gardener::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.Gardener",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.HorvikTheArmourerOpenPk" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::horvik_the_armourer_open_pk::HorvikTheArmourerOpenPk::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.HorvikTheArmourerOpenPk",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.Kresh" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::kresh::Kresh::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.Kresh",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.Lily" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::lily::Lily::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.Lily",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.LowesArcheryOpenPk" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::lowes_archery_open_pk::LowesArcheryOpenPk::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.LowesArcheryOpenPk",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.LundailOpenPk" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::lundail_open_pk::LundailOpenPk::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.LundailOpenPk",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.MasterFisher" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::master_fisher::MasterFisher::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.MasterFisher",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.PeterSkippin" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::peter_skippin::PeterSkippin::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.PeterSkippin",
                triggers: Triggers { kill_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.PkBot" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::pk_bot::PkBot::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.PkBot",
                triggers: Triggers {
                    attack_npc: Some(p.clone()),
                    kill_npc: Some(p.clone()),
                    spell_npc: Some(p.clone()),
                    talk_npc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.PointsStore" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::points_store::PointsStore::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.PointsStore",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.RobinBanks" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::robin_banks::RobinBanks::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.RobinBanks",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.ScotRuth" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::scot_ruth::ScotRuth::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.ScotRuth",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.Sedridor" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::sedridor::Sedridor::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.Sedridor",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.ToddSandyman" => {
            let p = fastrsc_content_custom::plugins::custom::npcs::todd_sandyman::ToddSandyman::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.ToddSandyman",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.npcs.VarrockSwordsOpenPk" => {
            let p =
                fastrsc_content_custom::plugins::custom::npcs::varrock_swords_open_pk::VarrockSwordsOpenPk::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.npcs.VarrockSwordsOpenPk",
                triggers: Triggers { op_npc: Some(p.clone()), talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: Some(p.clone()),
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.quests.free.PeelingTheOnion" => {
            let p = fastrsc_content_common::plugins::custom::quests::free::peeling_the_onion::PeelingTheOnion::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.quests.free.PeelingTheOnion",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.quests.members.RuneMysteries" => {
            let p = fastrsc_content_common::plugins::custom::quests::members::rune_mysteries::RuneMysteries::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.quests.members.RuneMysteries",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: Some(p.clone()),
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.skills.cooking.NewCookingRecipes" => {
            let p =
                fastrsc_content_custom::plugins::custom::skills::cooking::new_cooking_recipes::NewCookingRecipes::new(
                    cx,
                )?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.skills.cooking.NewCookingRecipes",
                triggers: Triggers { op_inv: Some(p.clone()), use_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.skills.harvesting.Harvesting" => {
            let p = fastrsc_content_custom::plugins::custom::skills::harvesting::harvesting::Harvesting::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.skills.harvesting.Harvesting",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.skills.runecraft.RawRuneStone" => {
            let p = fastrsc_content_custom::plugins::custom::skills::runecraft::raw_rune_stone::RawRuneStone::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.skills.runecraft.RawRuneStone",
                triggers: Triggers { op_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.skills.runecraft.RuneTalisman" => {
            let p = fastrsc_content_custom::plugins::custom::skills::runecraft::rune_talisman::RuneTalisman::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.skills.runecraft.RuneTalisman",
                triggers: Triggers { op_inv: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.custom.skills.runecraft.Runecraft" => {
            let p = fastrsc_content_custom::plugins::custom::skills::runecraft::runecraft::Runecraft::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.custom.skills.runecraft.Runecraft",
                triggers: Triggers {
                    op_loc: Some(p.clone()),
                    use_inv: Some(p.clone()),
                    use_loc: Some(p.clone()),
                    ..Triggers::default()
                },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.retro.itemactions.KeyOnGate" => {
            let p = fastrsc_content_retro::plugins::retro::itemactions::key_on_gate::KeyOnGate::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.retro.itemactions.KeyOnGate",
                triggers: Triggers { use_loc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.retro.npcs.Guide" => {
            let p = fastrsc_content_retro::plugins::retro::npcs::guide::Guide::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.retro.npcs.Guide",
                triggers: Triggers { talk_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.retro.tasks.WineFermentation" => {
            let p = fastrsc_content_retro::plugins::retro::tasks::wine_fermentation::WineFermentation::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.retro.tasks.WineFermentation",
                triggers: Triggers { wine_ferment: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.AttackPlayer" => {
            let p = fastrsc_content_common::plugins::shared::attack_player::AttackPlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.AttackPlayer",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.DropObject" => {
            let p = fastrsc_content_common::plugins::shared::drop_object::DropObject::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.DropObject",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.EscapeNpc" => {
            let p = fastrsc_content_common::plugins::shared::escape_npc::EscapeNpc::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.EscapeNpc",
                triggers: Triggers { escape_npc: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.MagePlayer" => {
            let p = fastrsc_content_common::plugins::shared::mage_player::MagePlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.MagePlayer",
                triggers: Triggers { spell_player: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.PlayerDeath" => {
            let p = fastrsc_content_common::plugins::shared::player_death::PlayerDeath::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.PlayerDeath",
                triggers: Triggers { player_death: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.PlayerLogin" => {
            let p = fastrsc_content_common::plugins::shared::player_login::PlayerLogin::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.PlayerLogin",
                triggers: Triggers { player_login: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.PlayerLogout" => {
            let p = fastrsc_content_common::plugins::shared::player_logout::PlayerLogout::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.PlayerLogout",
                triggers: Triggers { player_logout: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.QuestRewardRegistrar" => {
            let p = fastrsc_content_common::plugins::shared::quest_reward_registrar::QuestRewardRegistrar::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.QuestRewardRegistrar",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: Some(p.clone()),
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.RangePlayer" => {
            let p = fastrsc_content_common::plugins::shared::range_player::RangePlayer::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.RangePlayer",
                triggers: Triggers { player_range_player: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.ServerStartup" => {
            let p = fastrsc_content_common::plugins::shared::server_startup::ServerStartup::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.ServerStartup",
                triggers: Triggers { startup: Some(p.clone()), ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        "fastrsc.content.plugins.shared.constants.Quests" => {
            let p = fastrsc_content_common::plugins::shared::constants::quests::Quests::new(cx)?;
            cx.register_plugin(p.clone());
            Plugin {
                name: "fastrsc.content.plugins.shared.constants.Quests",
                triggers: Triggers { ..Triggers::default() },
                instance: p.clone(),
                mini_game: None,
                quest: None,
                registrar: None,
                shop: None,
                resumer: None,
            }
        }
        _ => return Ok(None),
    }))
}
