// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Baraek.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Baraek {
    me: Weak<Baraek>,
}
impl Baraek {
    pub fn new(cx: &Cx) -> Result<Rc<Baraek>> {
        Ok(Rc::new_cyclic(|me| Baraek { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Baraek> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn baraek_dialogue(&self, cx: &Cx, player: Player, n: Npc, chosen_option: i32) -> Result<()> {
        let mut bargained: bool = false;
        if chosen_option == 0 {
            say(cx, Some(player), Some(n), &["Can you tell me where I can find the phoenix gang?"]).await?;
            npcsay(cx, Some(player), Some(n), &["Sh Sh, not so loud", "You don't want to get me in trouble"]).await?;
            say(cx, Some(player), Some(n), &["So do you know where they are?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "I may do",
                    "Though I don't want to get into trouble for revealing their hideout",
                    "Now if I was say 20 gold coins richer",
                    "I may happen to be more inclined to take that sort of risk",
                ],
            )
            .await?;
            let sub_menu: i32 = multi(
                cx,
                player,
                Some(n),
                &[
                    "Okay have 20 gold coins",
                    "No I don't like things like bribery",
                    "Yes I'd like to be 20 gold coins richer too",
                ],
            )
            .await?;
            if sub_menu == 0 {
                if !ifheld(cx, player, ItemId::COINS.id(), 20)? {
                    say(cx, Some(player), Some(n), &["Oops. I don't have 20 coins. Silly me."]).await?;
                } else {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Cheers",
                            "Ok to get to the gang hideout",
                            "After entering Varrock through the south gate",
                            "If you take the first turning east",
                            "Somewhere along there is an alleyway to the south",
                            "The door at the end of there is the entrance to the phoenix gang",
                            "They're operating there under the name of the VTAM corporation",
                            "Be careful",
                            "The phoenix gang ain't the types to be messed with",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Thanks"]).await?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 2 {
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV,
                            3,
                        )?;
                    }
                }
            } else if sub_menu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Heh, if you wanna deal with the phoenix gang",
                        "They're involved in much worse than a bit of bribery",
                    ],
                )
                .await?;
            } else if sub_menu == 2 {
                //nothing
            }
        } else if chosen_option == 1 {
            say(cx, Some(player), Some(n), &["Can you sell me some furs?"]).await?;
            npcsay(cx, Some(player), Some(n), &["Yeah sure they're 20 gold coins a piece"]).await?;
            let mut can_haggle: bool = true;
            if player.get_config(cx)?.influence_instead_qp(cx)?
                && (player.get_skills(cx)?.get_level(cx, skill::influence(cx)?.id(cx)?)? < 5)
            {
                can_haggle = false;
            }
            let fur_options: List<String> = List::new();
            fur_options.add("Yeah, okay here you go".to_string());
            fur_options.add("20 gold coins thats an outrage".to_string());
            let final_fur_options: Arr<Option<String>> = Arr::filled(fur_options.size(), None)?;
            let opts: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &fur_options.to_array_into(&final_fur_options).to_vec(),
            )
            .await?; //do not send over
            if opts == 0 {
                if !ifheld(cx, player, ItemId::COINS.id(), 20)? {
                    say(cx, Some(player), Some(n), &["Oh dear I don't seem to have enough money"]).await?;
                    if can_haggle {
                        npcsay(cx, Some(player), Some(n), &["Well, okay I'll go down to 18 coins"]).await?;
                        bargained = true;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["Yeah okay here you go"]).await?;
                    // The coins may be gone by the end of the line, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.message(cx, Some("You buy a fur from Baraek"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::FUR.id())?))?;
                }
            } else if opts == 1 {
                say(cx, Some(player), Some(n), &["20 gold coins that's an outrage"]).await?;
                if !can_haggle {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well I can't go any cheaper than that mate", "I have a family to feed"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Ah well never mind"]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Well, okay I'll go down to 18"]).await?;
                    bargained = true;
                }
            }
        } else if chosen_option == 2 {
            say(cx, Some(player), Some(n), &["Hello I am in search of a quest"]).await?;
            npcsay(cx, Some(player), Some(n), &["Sorry kiddo, I'm a fur trader not a damsel in distress"]).await?;
        } else if chosen_option == 3 {
            say(cx, Some(player), Some(n), &["Would you like to buy my fur?"]).await?;
            npcsay(cx, Some(player), Some(n), &["Lets have a look at it"]).await?;
            player.message(cx, Some("Baraek examines a fur"))?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["It's not in the best of condition", "I guess I could give 12 coins to take it off your hands"],
            )
            .await?;
            let opts: i32 =
                multi(cx, player, Some(n), &["Yeah that'll do", "I think I'll keep hold of it actually"]).await?;
            if opts == 0 {
                mes(cx, &["You give Baraek a fur"])?;
                delay(cx, 3).await?;
                mes(cx, &["And he gives you twelve coins"])?;
                delay(cx, 3).await?;
                // The menu can land here with no fur held, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FUR.id())?))? == ((-1) as i64) {
                    return Ok(());
                }
                give(cx, Some(player), ItemId::COINS.id(), 12)?;
            } else if opts == 1 {
                npcsay(cx, Some(player), Some(n), &["Oh ok", "Didn't want it anyway"]).await?;
            }
        } else if chosen_option == 4 {
            say(cx, Some(player), Some(n), &["Would you like to buy my grey wolf fur?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Grey wolf fur, now you're talking", "Hmm I'll give you 120 per fur, does that sound fair?"],
            )
            .await?;
            let wolfmenu: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Yep sounds fine", "No I almost got my throat torn out by a wolf to get this"],
            )
            .await?;
            //do not send over
            if wolfmenu == 0 {
                say(cx, Some(player), Some(n), &["Yep that sounds fine"]).await?;
                let count: i32 =
                    player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::GREY_WOLF_FUR.id())?;
                for i in 0..count {
                    // A wolf fur may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GREY_WOLF_FUR.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    give(cx, Some(player), ItemId::COINS.id(), 120)?;
                    delay_none(cx).await?;
                }
            } else if wolfmenu == 1 {
                say(cx, Some(player), Some(n), &["No I almost got my throat torn out by a wolf to get this"]).await?;
            }
        }
        if bargained {
            let sub_opts: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Okay here you go", "No thanks I'll leave it"],
            )
            .await?;
            //do not send over
            if sub_opts == 0 {
                if !ifheld(cx, player, ItemId::COINS.id(), 18)? {
                    say(cx, Some(player), Some(n), &["Oh dear I don't seem to have enough money"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well I can't go any cheaper than that mate", "I have a family to feed"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Ah well never mind"]).await?;
                } else {
                    say(cx, Some(player), Some(n), &["Okay here you go"]).await?;
                    // The coins may be gone by the end of the line, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 18)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.message(cx, Some("You buy a fur from Baraek"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::FUR.id())?))?;
                }
            } else if sub_opts == 1 {
                say(cx, Some(player), Some(n), &["No thanks, I'll leave it"]).await?;
                npcsay(cx, Some(player), Some(n), &["It's your loss mate"]).await?;
            }
        }
        Ok(())
    }
    pub fn can_get_info_gang(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 2)
            || ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 3)
                && (!player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?)));
    }
}
impl TalkNpcTrigger for Baraek {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut menu: i32 = 0;
            let has_fur: bool = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::FUR.id())?;
            let has_wolf_fur: bool =
                player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GREY_WOLF_FUR.id())?;
            let options: List<String> = List::new();
            let mut start: i32 = 0;
            let mut skip: i32 = 0;
            skip = -1;
            start = 0;
            if self.can_get_info_gang(cx, player)? {
                options.add("Can you tell me where I can find the phoenix gang?".to_string());
            } else {
                start = 1; // menu start at 1
            }
            options.add("Can you sell me some furs?".to_string());
            options.add("Hello. I am in search of a quest".to_string());
            if has_fur {
                options.add("Would you like to buy my fur?".to_string());
                // The quest option has no full stop whenever a fur option is shown, a deliberate deviation (design §2, U185).
                options.set(
                    options.index_of(&"Hello. I am in search of a quest".to_string()),
                    "Hello I am in search of a quest".to_string(),
                )?;
            }
            if has_wolf_fur && player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                if !has_fur {
                    // The wolf fur's place counted as shown, a deliberate deviation (design §2, U185).
                    skip = start + options.size(); // skip option of fur
                    // also changed "Hello. I am in search of a quest" to "Hello I am in search of a quest"
                    options.set(
                        options.index_of(&"Hello. I am in search of a quest".to_string()),
                        "Hello I am in search of a quest".to_string(),
                    )?;
                }
                options.add("Would you like to buy my grey wolf fur?".to_string());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            menu =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_array_into(&final_options).to_vec())
                    .await?; //do not send over
            if menu >= 0 {
                menu += start;
                if menu == skip {
                    // wolf fur selected but was shown in position of reg fur, selection+1
                    menu += 1;
                }
                self.baraek_dialogue(cx, player, n, menu).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARAEK.id());
    }
}
