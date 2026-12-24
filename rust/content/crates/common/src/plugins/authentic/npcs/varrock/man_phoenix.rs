// Translated from fastrsc/content/plugins/authentic/npcs/varrock/ManPhoenix.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ManPhoenix {
    me: Weak<ManPhoenix>,
}
impl ManPhoenix {
    pub fn new(cx: &Cx) -> Result<Rc<ManPhoenix>> {
        Ok(Rc::new_cyclic(|me| ManPhoenix { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ManPhoenix> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn indirect_talk_to_straven(cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let man: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::STRAVEN.id(), 20)?;
        if ShieldOfArrav::is_black_arm_gang(cx, player)? {
            if man.is_some() {
                npcsay(cx, Some(player), man, &["hey get away from there", "Black arm dog"]).await?;
                nn(&man)?.set_chasing(cx, Some(player))?;
            }
        } else if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? >= 0)
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? < 5)
        {
            ManPhoenix::straven_dialogue(cx, player, n, false).await?;
        }
        Ok(())
        //any other condition inexistent, should open door
    }
    pub async fn straven_dialogue(cx: &Cx, player: Player, n: Option<Npc>, direct_talk: bool) -> Result<()> {
        let man: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::STRAVEN.id(), 20)?;
        if ShieldOfArrav::is_black_arm_gang(cx, player)? {
            if man.is_some() {
                npcsay(cx, Some(player), man, &["hey get away from there", "Black arm dog"]).await?;
                nn(&man)?.set_chasing(cx, Some(player))?;
            }
        } else if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)? >= 1)
            && ShieldOfArrav::is_phoenix_gang(cx, player)?
        {
            if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MASTER_THIEF_ARMBAND.id(), None)?)
                && player.get_cache(cx)?.has_key(cx, Some("armband"))?
            {
                say(cx, Some(player), n, &["I have lost my master thief armband"]).await?;
                npcsay(cx, Some(player), n, &["You need to be more careful", "Ah well", "Have this spare"]).await?;
                give(cx, Some(player), ItemId::MASTER_THIEF_ARMBAND.id(), 1)?;
                return Ok(());
            } else if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CANDLESTICK.id(), Some(false))?
                && player.get_cache(cx)?.has_key(cx, Some("killed_grip"))?)
                && (!player.get_cache(cx)?.has_key(cx, Some("armband"))?)
            {
                say(cx, Some(player), n, &["I have retrieved a candlestick"]).await?;
                npcsay(cx, Some(player), n, &["Hmm not a bad job", "Let's see it, make sure it's genuine"]).await?;
                player.message(cx, Some("You hand Straven the candlestick"))?;
                // The candlestick may be gone by the end of the dialogue, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CANDLESTICK.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                say(cx, Some(player), n, &["So is this enough to get me a master thieves armband?"]).await?;
                npcsay(cx, Some(player), n, &["Hmm I dunno", "I suppose I'm in a generous mood today"]).await?;
                player.message(cx, Some("Straven hands you a master thief armband"))?;
                give(cx, Some(player), ItemId::MASTER_THIEF_ARMBAND.id(), 1)?;
                player.get_cache(cx)?.store(cx, Some("armband"), true)?;
                return Ok(());
            }
            say(cx, Some(player), n, &["How would I go about getting a master thieves armband?"]).await?;
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "Ooh tricky stuff, took me years to get that rank",
                    "Well what some of aspiring thieves in our gang are working on right now",
                    "Is to steal some very valuable rare candlesticks",
                    "From scarface Pete - the pirate leader on Karamja",
                    "His security is good enough and the target valuable enough",
                    "That might be enough to get you the rank",
                    "Go talk to our man Alfonse the waiter in the shrimp and parrot",
                    "Use the secret word gherkin to show you're one of us",
                ],
            )
            .await?;
            if !player.get_cache(cx)?.has_key(cx, Some("pheonix_mission"))? {
                player.get_cache(cx)?.store(cx, Some("pheonix_mission"), true)?;
            }
            if !player.get_cache(cx)?.has_key(cx, Some("pheonix_alf"))? {
                player.get_cache(cx)?.store(cx, Some("pheonix_alf"), true)?;
            }
        } else if (((!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::PHOENIX_GANG_WEAPON_KEY.id())?)
            && (!player.get_carried_items(cx)?.has_catalog_id(
                cx,
                ItemId::PHOENIX_GANG_WEAPON_KEY.id(),
                Some(false),
            )?))
            && ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? >= 5)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? < 0)))
            && ShieldOfArrav::is_phoenix_gang(cx, player)?
        {
            npcsay(cx, Some(player), n, &["Greetings fellow gang member"]).await?;
            say(cx, Some(player), n, &["I have lost the key you gave me"]).await?;
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "You need to be more careful",
                    "We don't want that key falling into the wrong hands",
                    "Ah well",
                    "Have this spare",
                ],
            )
            .await?;
            give(cx, Some(player), ItemId::PHOENIX_GANG_WEAPON_KEY.id(), 1)?;
            mes(cx, &["Straven hands you a key"])?;
            delay(cx, 3).await?;
        } else if (((player.get_config(cx)?.old_quest_mechanics(cx)?
            && (!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::PHOENIX_GANG_KEY.id())?))
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PHOENIX_GANG_KEY.id(), Some(false))?))
            && ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? >= 5)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? < 0)))
            && ShieldOfArrav::is_phoenix_gang(cx, player)?
        {
            // unknown real dialogue for reclaiming
            // placed here similar to how is for retrieving weapon key
            npcsay(cx, Some(player), n, &["Greetings fellow gang member"]).await?;
            say(cx, Some(player), n, &["I have lost the hideout key you gave me"]).await?;
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "You need to be more careful",
                    "We don't want that key falling into the wrong hands",
                    "Ah well",
                    "Have this spare",
                ],
            )
            .await?;
            give(cx, Some(player), ItemId::PHOENIX_GANG_KEY.id(), 1)?;
            mes(cx, &["Straven hands you a key"])?;
            delay(cx, 3).await?;
        } else if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 4)
            && ShieldOfArrav::is_phoenix_gang(cx, player)?)
            || (player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?
                && ((player.get_cache(cx)?.get_int(cx, "arrav_mission")? & 2) == ShieldOfArrav::PHOENIX_MISSION))
        {
            npcsay(cx, Some(player), n, &["Hows your little mission going?"]).await?;
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SCROLL.id())? {
                say(cx, Some(player), n, &["I have the intelligence report"]).await?;
                npcsay(cx, Some(player), n, &["Lets see it then"]).await?;
                mes(cx, &["You hand over the report"])?;
                delay(cx, 3).await?;
                // The report may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SCROLL.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["The man reads the report"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Yes this is very good",
                        "Ok you can join the phoenix gang",
                        "I am Straven, one of the gang leaders",
                    ],
                )
                .await?;
                say(cx, Some(player), n, &["Nice to meet you"]).await?;
                npcsay(cx, Some(player), n, &["Here is a key"]).await?;
                mes(cx, &["Straven hands you a key"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::PHOENIX_GANG_WEAPON_KEY.id(), 1)?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &["It will let you enter our weapon supply area", "Round the front of this building"],
                )
                .await?;
                if player.get_config(cx)?.old_quest_mechanics(cx)? {
                    // Recreated RSC retro mechanic
                    npcsay(cx, Some(player), n, &["And here is another key"]).await?;
                    mes(cx, &["Straven hands you another key"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::PHOENIX_GANG_KEY.id(), 1)?;
                    npcsay(cx, Some(player), n, &["It will let you enter our hideout"]).await?;
                }
                player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV, 5)?;
                if !player.get_cache(cx)?.has_key(cx, Some("arrav_gang"))? {
                    // player got traded the report or had it before starting mission
                    player.get_cache(cx)?.set(cx, "arrav_gang", ShieldOfArrav::PHOENIX_GANG)?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))? {
                    player.get_cache(cx)?.remove(cx, Some("arrav_mission"))?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("spoken_tramp"))? {
                    player.get_cache(cx)?.remove(cx, Some("spoken_tramp"))?;
                }
            } else {
                say(cx, Some(player), n, &["I haven't managed to find the report yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &["You need to kill Jonny the beard", "Who should be in the blue moon inn"],
                )
                .await?;
            }
        } else if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 5)
            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? < 0))
            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)? == (-1))
        {
            ManPhoenix::member_of_phoenix_conversation(cx, player, n).await?;
        } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? <= 3 {
            ManPhoenix::default_conversation(cx, player, n, direct_talk).await?;
        }
        Ok(())
    }
    pub async fn member_of_phoenix_conversation(cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        if ShieldOfArrav::is_phoenix_gang(cx, player)? {
            npcsay(cx, Some(player), n, &["Greetings fellow gang member"]).await?;
            let options: List<String> = List::new();
            options.add("I've heard you've got some cool treasures in this place".to_string());
            options.add("Any suggestions for where I can go thieving?".to_string());
            options.add("Where's the Blackarm gang hideout?".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, n, &options.to_array_into(&final_options).to_vec()).await?;
            if option == 0 {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Oh yeah, we've all stolen some stuff in our time",
                        "The candlesticks down here",
                        "Were quite a challenge to get out the palace",
                    ],
                )
                .await?;
                say(cx, Some(player), n, &["And the shield of Arrav", "I heard you got that"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "hmm",
                        "That was a while ago",
                        "We don't even have all the shield anymore",
                        "About 5 years ago",
                        "We had a massive fight in our gang",
                        "The shield got broken in half during the fight",
                        "Shortly after the fight",
                        "Some gang members decided",
                        "They didn't want to be part of our gang anymore",
                        "So they split off to form their own gang",
                        "The black arm gang",
                        "On their way out",
                        "They looted what treasures they could from us",
                        "Which included one of the halves of the shield",
                        "We've been rivals with the black arms ever since",
                    ],
                )
                .await?;
            } else if option == 1 {
                npcsay(cx, Some(player), n, &["You can always try the market", "Lots of opportunity there"]).await?;
            } else if option == 2 {
                say(cx, Some(player), n, &["I wanna go sabotage em"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "That would be a little tricky",
                        "Their security is pretty good",
                        "Not as good as ours obviously",
                        "But still good",
                        "If you really want to go there",
                        "It is in the alleyway",
                        "To the west as you come in the south gate",
                        "One of our operatives is often near the alley",
                        "A red haired tramp",
                        "He may be able to give you some ideas",
                    ],
                )
                .await?;
                say(cx, Some(player), n, &["Thanks for the help"]).await?;
            }
        }
        Ok(())
    }
    pub async fn default_conversation(cx: &Cx, player: Player, n: Option<Npc>, direct_talk: bool) -> Result<()> {
        if direct_talk {
            say(cx, Some(player), n, &["What's through that door?"]).await?;
        }
        npcsay(
            cx,
            Some(player),
            n,
            &[
                "Heh you can't go in there",
                "Only authorised personnel of the VTAM corporation are allowed beyond this point",
            ],
        )
        .await?;
        let options: List<String> = List::new();
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 3 {
            options.add("I know who you are".to_string());
        }
        options.add("How do I get a job with the VTAM corporation?".to_string());
        options.add("Why not?".to_string());
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let mut option: i32 = multi(cx, player, n, &options.to_array_into(&final_options).to_vec()).await?;
        if option == 2 {
            npcsay(cx, Some(player), n, &["Sorry that is classified information"]).await?;
        } else if option == 1 {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 3 {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Get a copy of the Varrock Herald",
                        "If we have any positions right now",
                        "They'll be advertised in there",
                    ],
                )
                .await?;
            } else {
                npcsay(cx, Some(player), n, &["Sorry that is classified information"]).await?;
            }
        } else if option == 0 {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 3 {
                npcsay(cx, Some(player), n, &["I see", "Carry on"]).await?;
                say(
                    cx,
                    Some(player),
                    n,
                    &[
                        "This is the headquarters of the Phoenix Gang",
                        "The most powerful crime gang this city has seen",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), n, &["And supposing we were this crime gang", "What would you want with us?"])
                    .await?;
                option = multi(
                    cx,
                    player,
                    n,
                    &["I'd like to offer you my services", "I want nothing. I was just making sure you were them"],
                )
                .await?;
                if option == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You mean you'd like to join the phoenix gang?",
                            "Well the phoenix gang doesn't let people join just like that",
                            "You can't be too careful, you understand",
                            "Generally someone has to prove their loyalty before they can join",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), n, &["How would I go about this?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Let me think",
                            "I have an idea",
                            "A rival gang of ours",
                            "Called the black arm gang",
                            "Is meant to be meeting their contact from Port Sarim today",
                            "In the blue moon inn",
                            "By the south entrance to this city",
                            "The name of the contact is Jonny the beard",
                            "Kill him and bring back his intelligence report",
                        ],
                    )
                    .await?;
                    if player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?
                        && ((player.get_cache(cx)?.get_int(cx, "arrav_mission")? & 2) != ShieldOfArrav::PHOENIX_MISSION)
                    {
                        player.get_cache(cx)?.set(cx, "arrav_mission", ShieldOfArrav::ANY_MISSION)?;
                    } else if !player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))? {
                        player.get_cache(cx)?.set(cx, "arrav_mission", ShieldOfArrav::PHOENIX_MISSION)?;
                    }
                    say(cx, Some(player), n, &["Ok, I'll get on it"]).await?;
                } else if option == 1 {
                    npcsay(cx, Some(player), n, &["Well stop wasting my time"]).await?;
                }
            } else {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Get a copy of the Varrock Herald",
                        "If we have any positions right now",
                        "They'll be advertised in there",
                    ],
                )
                .await?;
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for ManPhoenix {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            ManPhoenix::straven_dialogue(cx, player, Some(n), true).await?;
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::STRAVEN.id());
    }
}
