// Translated from fastrsc/content/plugins/authentic/minigames/fishingtrawler/Murphy.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::content::minigame::fishingtrawler::fishing_trawler::FishingTrawler;
use fastrsc_content_api::api::content::minigame::fishingtrawler::fishing_trawler::TrawlerBoat;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Murphy {
    me: Weak<Murphy>,
}
impl Murphy {
    pub fn new(cx: &Cx) -> Result<Rc<Murphy>> {
        Ok(Rc::new_cyclic(|me| Murphy { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Murphy> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn show_start_option(
        &self,
        cx: &Cx,
        player: Player,
        n: Npc,
        show_option_fish: bool,
        show_option_not_safe: bool,
        show_option_help: bool,
    ) -> Result<()> {
        let options: List<String> = List::new();
        if show_option_fish {
            options.add("what fish do you catch?".to_string());
        }
        if show_option_not_safe {
            options.add("your boat doesn't look too safe".to_string());
        }
        if show_option_help {
            options.add("could i help?".to_string());
        }
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
        if option == 2 {
            if show_option_help {
                self.chat_option_help(cx, player, n).await?;
            }
        } else if option == 1 {
            if show_option_fish {
                if show_option_not_safe {
                    Box::pin(self.chat_option_not_safe(cx, player, n)).await?;
                } else if show_option_help {
                    self.chat_option_help(cx, player, n).await?;
                }
            } else if show_option_not_safe {
                if show_option_help {
                    self.chat_option_help(cx, player, n).await?;
                }
            }
        } else if option == 0 {
            if show_option_fish {
                Box::pin(self.chat_option_fish(cx, player, n)).await?;
            } else if show_option_not_safe {
                Box::pin(self.chat_option_not_safe(cx, player, n)).await?;
            } else if show_option_help {
                self.chat_option_help(cx, player, n).await?;
            }
        }
        Ok(())
    }
    pub async fn chat_option_fish(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "i get all sorts, anything that lies on the sea bed",
                "you never know what you're going to get until...",
                "...you pull up the net",
            ],
        )
        .await?;
        Box::pin(self.show_start_option(cx, player, npc, false, true, true)).await?;
        Ok(())
    }
    pub async fn chat_option_not_safe(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(npc), &["that's because it's not, the dawn thing's full of holes"]).await?;
        say(cx, Some(player), Some(npc), &["oh, so i suppose you can't go out for a while"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "oh no, i don't let a few holes stop an experienced sailor like me",
                "i could sail these seas in a barrel",
                "i'll be going out soon enough",
            ],
        )
        .await?;
        Box::pin(self.show_start_option(cx, player, npc, true, false, true)).await?;
        Ok(())
    }
    pub async fn chat_option_help(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "well of course you can",
                "i'll warn you though, the seas are merciless",
                "and with out fishing experience you won't catch much",
            ],
        )
        .await?;
        mes(cx, &["you need a fishing level of 15 or above to catch any fish on the trawler"])?;
        delay(cx, 3).await?;
        npcsay(cx, Some(player), Some(npc), &["on occasions the net rip's, so you'll need some rope to repair it"])
            .await?;
        say(cx, Some(player), Some(npc), &["rope...ok"]).await?;
        npcsay(cx, Some(player), Some(npc), &["there's also a slight problem with leaks"]).await?;
        say(cx, Some(player), Some(npc), &["leaks!"]).await?;
        npcsay(cx, Some(player), Some(npc), &["nothing some swamp paste won't fix"]).await?;
        say(cx, Some(player), Some(npc), &["swamp paste?"]).await?;
        npcsay(cx, Some(player), Some(npc), &["oh, and one more thing...", "..i hope you're a good swimmer"]).await?;
        let gooption: i32 = multi(
            cx,
            player,
            Some(npc),
            &["actually, i think i'll leave it", "i'll be fine, lets go", "what's swamp paste?"],
        )
        .await?;
        match gooption {
            0 => {
                npcsay(cx, Some(player), Some(npc), &["bloomin' land lover's"]).await?;
            }
            1 => {
                self.lets_go(cx, player, npc).await?;
            }
            2 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["swamp tar mixed with flour...", "...which is then heated over a fire"],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["where can i find swamp tar?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["unfortunately the only supply of swamp tar is in the swamps below lumbridge"],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn lets_go(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["would you like to sail east or west?"]).await?;
        let choice: i32 =
            multi_player_npc_bool_strs(cx, player, Some(n), false, &["east please", "west please"]).await?;
        //do not send over
        let mut instance: Option<FishingTrawler> = None;
        if (choice == 0) || (choice == 1) {
            if choice == 0 {
                instance = player.get_world(cx)?.get_fishing_trawler_trawler_boat(cx, TrawlerBoat::EAST)?;
            } else if choice == 1 {
                instance = player.get_world(cx)?.get_fishing_trawler_trawler_boat(cx, TrawlerBoat::WEST)?;
            }
            if instance.is_some() && nn(&instance)?.is_available(cx)? {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "good stuff, jump aboard",
                        "ok m hearty, keep your eys pealed",
                        "i need you to clog up those holes quick time",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["i'm ready and waiting"]).await?;
                if !player.get_cache(cx)?.has_key(cx, Some("fishingtrawler"))? {
                    player.get_cache(cx)?.store(cx, Some("fishingtrawler"), true)?;
                }
                nn(&instance)?.add_player(cx, player)?;
            } else {
                npcsay(cx, Some(player), Some(n), &["sorry m hearty it appeears the boat is in the middle of a game"])
                    .await?;
                player.message(cx, Some("The boat should be available in a couple of minutes"))?;
            }
        }
        Ok(())
    }
    pub async fn onship(&self, cx: &Cx, n: Npc, player: Player) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["whoooahh sailor"]).await?;
        let mut option: i32 =
            multi(cx, player, Some(n), &["i've had enough,  take me back", "how you doing murphy?"]).await?;
        if option == 0 {
            npcsay(cx, Some(player), Some(n), &["haa .. the soft land lovers lost there see legs have they?"]).await?;
            say(cx, Some(player), Some(n), &["something like that"]).await?;
            npcsay(cx, Some(player), Some(n), &["we're too far out now, it'd be dangerous"]).await?;
            option = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["I insist murphy, take me back", "Ok then murphy, just keep us afloat"],
            )
            .await?;
            //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["i insist murphy, take me back"]).await?;
                npcsay(cx, Some(player), Some(n), &["ok, ok, i'll try, but don't say i didn't warn you"]).await?;
                mes(cx, &["murphy sharply turns the large ship"])?;
                delay(cx, 3).await?;
                mes(cx, &["the boats gone under"])?;
                delay(cx, 3).await?;
                mes(cx, &["you're lost at sea!"])?;
                delay(cx, 3).await?;
                if player.get_world(cx)?.get_fishing_trawler(cx, Some(player))?.is_some() {
                    nn(&player.get_world(cx)?.get_fishing_trawler(cx, Some(player))?)?.quit_player(cx, player)?;
                } else {
                    player.teleport_i32_i32_bool(cx, 302, 759, false)?;
                    action_sender::hide_fishing_trawler_interface(cx, Some(player))?;
                }
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["ok then murphy, just keep us afloat"]).await?;
                npcsay(cx, Some(player), Some(n), &["that's the attitude sailor"]).await?;
            }
        }
        if option == 1 {
            let rnd: i32 = data_conversions::random(cx, 0, 2)?;
            if rnd == 0 {
                npcsay(cx, Some(player), Some(n), &["don't bail..it's a waste of time", "just fill those holes"])
                    .await?;
            } else if rnd == 1 {
                npcsay(cx, Some(player), Some(n), &["it's a fierce sea today traveller", "you best hold on tight"])
                    .await?;
            } else if rnd == 2 {
                npcsay(cx, Some(player), Some(n), &["get those fishey's"]).await?;
            }
        }
        Ok(())
    }
}
impl MiniGameInterface for Murphy {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::FISHING_TRAWLER);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Fishing Trawler (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-game complete handled already
    }
}
impl TalkNpcTrigger for Murphy {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::MURPHY_LAND.id()) || (n.get_id(cx)? == NpcId::MURPHY_BOAT.id()))
            || (n.get_id(cx)? == NpcId::MURPHY_UNRELEASED.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MURPHY_LAND.id() {
                // Murphy on land
                if !player.get_cache(cx)?.has_key(cx, Some("fishingtrawler"))? {
                    say(cx, Some(player), Some(n), &["good day to you sir"]).await?;
                    npcsay(cx, Some(player), Some(n), &["well hello my brave adventurer"]).await?;
                    say(cx, Some(player), Some(n), &["what are you up to?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "getting ready to go fishing of course",
                            "there's no time to waste",
                            "i've got all the supplies i need from the shop at the end of the pier",
                            "they sell good rope, although their bailing buckets aren't too effective",
                        ],
                    )
                    .await?;
                    self.show_start_option(cx, player, n, true, true, true).await?;
                } else {
                    say(cx, Some(player), Some(n), &["hello again murphy"]).await?;
                    npcsay(cx, Some(player), Some(n), &["good day to you land lover"]).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("fishing_trawler_reward"))? {
                        npcsay(cx, Some(player), Some(n), &["It looks like your net is full from last trip"]).await?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["fancy hitting the high seas again?"]).await?;
                    let option: i32 =
                        multi(cx, player, Some(n), &["no thanks, i still feel ill from last time", "yes, lets do it"])
                            .await?;
                    if option == 0 {
                        npcsay(cx, Some(player), Some(n), &["hah..softy"]).await?;
                    } else if option == 1 {
                        self.lets_go(cx, player, n).await?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::MURPHY_BOAT.id() {
                // Murphy on the boat.
                self.onship(cx, n, player).await?;
            } else if n.get_id(cx)? == NpcId::MURPHY_UNRELEASED.id() { // Another murphy potentially non existent
            }
            Ok(())
        })
    }
}
/*
 * IMPORTANT NOTES:
 * <p>
 * NPC: 734
 * START EAST: 272, 741 START WEST: 320, 741 GO
 * UNDER EAST: 248, 729 UNDER WEST: 296, 729
 * FAIL - AFTER GO UNDER EAST: 254, 759
 * (SHARED) FAIL - AFTER GO UNDER WEST AND/OR QUIT MINI-GAME: 302, 759 GO
 * BACK FROM FAIL LOCATION: 550, 711
 */
