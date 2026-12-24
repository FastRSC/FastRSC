// Translated from fastrsc/content/plugins/authentic/quests/free/KnightsSword.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct KnightsSword {
    me: Weak<KnightsSword>,
}
impl KnightsSword {
    pub const VYVINS_CUPBOARD_OPEN: i32 = 175;
    pub const VYVINS_CUPBOARD_CLOSED: i32 = 174;
    pub const CUPBOARD_Y: i32 = 2454;
    pub fn new(cx: &Cx) -> Result<Rc<KnightsSword>> {
        Ok(Rc::new_cyclic(|me| KnightsSword { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KnightsSword> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn vyvin_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["Hello"]).await?;
        npcsay(cx, Some(player), Some(n), &["Greetings traveller"]).await?;
        let options: List<String> = List::new();
        options.add("Do you have anything to trade?".to_string());
        options.add("Why are there so many knights in this city?".to_string());
        if nn(&config(cx)?)?.want_custom_sprites(cx)? {
            options.add("I wanted to ask you about your cape".to_string());
        }
        let option: i32 = multi(cx, player, Some(n), &options.to_array().to_vec()).await?;
        if option == 0 {
            npcsay(cx, Some(player), Some(n), &["No I'm sorry"]).await?;
        } else if option == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "We are the White Knights of Falador",
                    "We are the most powerfull order of knights in the land",
                    "We are helping the king Vallance rule the kingdom",
                    "As he is getting old and tired",
                ],
            )
            .await?;
        } else if nn(&config(cx)?)?.want_custom_sprites(cx)? && (option == 2) {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["This is the cape of defense", "Given to knights who are exceptional at surviving"],
            )
            .await?;
            if player.get_skills(cx)?.get_max_stat(cx, skill::defense(cx)?.id(cx)?)? >= 99 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You look like someone who is quite formidable",
                        "I can sell you your own defense cape for 99,000 gold coins",
                    ],
                )
                .await?;
                let choice: i32 = multi(cx, player, Some(n), &["Yes please", "no thankyou"]).await?;
                if choice == 0 {
                    if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 99000 {
                        mes(cx, &["You hand the gold to Sir Vyvin"])?;
                        delay(cx, 3).await?;
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                            > ((-1) as i64)
                        {
                            mes(cx, &["He presents you with your own Defense cape"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::DEFENSE_CAPE.id(), 1)?;
                            npcsay(cx, Some(player), Some(n), &["May this cape protect you against the fiercest foes"])
                                .await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Apologies, friend", "It looks like you aren't carrying enough coins"],
                        )
                        .await?;
                    }
                } else if choice == (-1) {
                    return Ok(());
                }
            }
            // This will play at the end of all dialog trees
            if player.get_quest_stage(cx, nn(&cx.statics::<QuestStatics>()?.the_knights_sword.get().id(cx)?)?)? == (-1)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Now if you'll excuse me",
                        "I must get back to looking for my father's portrait",
                        "I swear I left it in this cupboard...",
                    ],
                )
                .await?;
            }
        }
        Ok(())
    }
    pub async fn dwarf_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let choices: List<String> = List::new();
        let goodbye_nice_day: String = "Have a nice day".to_string();
        let goodbye_nevermind: String = "Nevermind".to_string();
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            -1 => {
                say(cx, Some(player), Some(n), &["Thanks for your help in getting the sword for me"]).await?;
                npcsay(cx, Some(player), Some(n), &["No worries mate"]).await?;
                if self.can_buy_cape(cx, player)? {
                    self.skillcape(cx, player, n, goodbye_nice_day.clone()).await?;
                }
            }
            0 => {
                if !self.can_buy_cape(cx, player)? {
                    player.message(cx, Some("Thurgo doesn't appear to be interested in talking"))?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Eh?"]).await?;
                    self.skillcape(cx, player, n, goodbye_nevermind.clone()).await?;
                }
            }
            1 => {
                say(cx, Some(player), Some(n), &["Hello are you are an Imcando Dwarf?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Yeah what about it?"]).await?;
                if self.can_buy_cape(cx, player)? {
                    self.skillcape(cx, player, n, goodbye_nevermind.clone()).await?;
                }
            }
            2 => {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::REDBERRY_PIE.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["Hello are you are an Imcando Dwarf?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Yeah what about it?"]).await?;
                    if self.can_buy_cape(cx, player)? {
                        self.skillcape(cx, player, n, goodbye_nevermind.clone()).await?;
                    }
                } else {
                    choices.add("Hello are you an Imcando Dwarf?".to_string());
                    choices.add("Would you like some redberry pie?".to_string());
                    if self.can_buy_cape(cx, player)? {
                        choices.add("What's that cape you've got on?".to_string());
                    }
                    let mut option: i32 =
                        multi_player_npc_bool_strs(cx, player, Some(n), false, &choices.to_array().to_vec()).await?; //do not send over
                    if option == 0 {
                        say(cx, Some(player), Some(n), &["Hello are you an Imcando Dwarf?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Yeah what about it?"]).await?;
                        option = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Would you like some redberry  Pie?", "Can you make me a special sword?"],
                        )
                        .await?;
                        //do not send over
                        if option == 0 {
                            say(cx, Some(player), Some(n), &["Would you like some redberry Pie?"]).await?;
                            self.give_pie(cx, player, n).await?;
                        } else if option == 1 {
                            say(cx, Some(player), Some(n), &["Can you make me a special sword?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["no I don't do that anymore", "I'm getting old"])
                                .await?;
                        }
                    } else if option == 1 {
                        say(cx, Some(player), Some(n), &["Would you like some redberry Pie?"]).await?;
                        self.give_pie(cx, player, n).await?;
                    } else if option == 2 {
                        say(cx, Some(player), Some(n), &["What's that cape you've got on?"]).await?;
                        self.skillcape(cx, player, n, "yes".to_string()).await?;
                    }
                }
            }
            3 => {
                say(cx, Some(player), Some(n), &["Can you make me a special sword?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well after you've brought me such a great pie",
                        "I guess I should give it a go",
                        "What sort of sword is it?",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I need you to make a sword for one of Falador's knights",
                        "He had one which was passed down through five generations",
                        "But his squire has lost it",
                        "So we need an identical one to replace it",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "A Knight's sword eh?",
                        "Well I'd need to know exactly how it looked",
                        "Before I could make a new one",
                        "All the Faladian knights used to have swords with different designs",
                        "could you bring me a picture or something?",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["I'll see if I can find one", "I'll go and ask his squire"]).await?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
            }
            4 => {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PORTRAIT.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["I have found a picture of the sword I would like you to make"])
                        .await?;
                    player.message(cx, Some("You give the portrait to Thurgo"))?;
                    // The portrait may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PORTRAIT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    mes(cx, &["Thurgo studies the portrait"])?;
                    delay(cx, 3).await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ok you'll need to get me some stuff for me to make this",
                            "I'll need two Iron bars to make the sword to start with",
                            "I'll also need an ore called blurite",
                            "It's useless for making actual weapons for fighting with",
                            "But I'll need some as decoration for the hilt",
                            "It is a fairly rare sort of ore",
                            "The only place I know where to get it",
                            "Is under this cliff here",
                            "But it is guarded by a very powerful ice giant",
                            "Most the rocks in that clif are pretty useless",
                            "Don't contain much of anything",
                            "But there's definitly some blurite in there",
                            "You'll need a little bit of mining experience",
                            "TO be able to find it",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Ok I'll go and find them"]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Have you got a picture of the sword for me yet?"]).await?;
                    say(cx, Some(player), Some(n), &["Sorry not yet"]).await?;
                    if self.can_buy_cape(cx, player)? {
                        self.skillcape(cx, player, n, "I'll go get it".to_string()).await?;
                    }
                }
            }
            5 | 6 => {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FALADIAN_KNIGHTS_SWORD.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["Thanks for your help in getting the sword for me"]).await?;
                    npcsay(cx, Some(player), Some(n), &["No worries mate"]).await?;
                    if self.can_buy_cape(cx, player)? {
                        self.skillcape(cx, player, n, goodbye_nice_day.clone()).await?;
                    }
                    return Ok(());
                }
                if ifheld(cx, player, ItemId::IRON_BAR.id(), 2)?
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLURITE_ORE.id(), Some(false))?
                {
                    npcsay(cx, Some(player), Some(n), &["How are you doing finding sword materials?"]).await?;
                    say(cx, Some(player), Some(n), &["I have them all"]).await?;
                    // The materials taken with the line and the sword given with its line, each wait after,
                    // a deliberate deviation (design §2, U216).
                    mes(cx, &["You give some blurite ore and two iron bars to Thurgo"])?;
                    // The bars or ore may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                    if (!ifheld(cx, player, ItemId::IRON_BAR.id(), 2)?)
                        || (!ifheld(cx, player, ItemId::BLURITE_ORE.id(), 1)?)
                    {
                        return Ok(());
                    }
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::IRON_BAR.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::IRON_BAR.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLURITE_ORE.id())?))?;
                    delay(cx, 3).await?;
                    mes(cx, &["Thurgo starts making a sword"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Thurgo hammers away"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Thurgo hammers some more"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Thurgo hands you a sword"])?;
                    give(cx, Some(player), ItemId::FALADIAN_KNIGHTS_SWORD.id(), 1)?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), Some(n), &["Thank you very much"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Just remember to call in with more pie some time"]).await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 6)?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["How are you doing finding sword materials?"]).await?;
                    say(cx, Some(player), Some(n), &["I haven't found everything yet"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well come back when you do", "Remember I need blurite ore and two iron bars"],
                    )
                    .await?;
                    if self.can_buy_cape(cx, player)? {
                        self.skillcape(cx, player, n, "Alright, I'll be back".to_string()).await?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub fn can_buy_cape(&self, cx: &Cx, player: Player) -> Result<bool> {
        if nn(&config(cx)?)?.want_custom_sprites(cx)?
            && (get_max_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? >= 99)
        {
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn skillcape(&self, cx: &Cx, player: Player, n: Npc, goodbye: String) -> Result<()> {
        if fastrsc_java::string::equals_ignore_case(&goodbye, "yes")
            || (multi(
                cx,
                player,
                Some(n),
                &[Some("What's that cape you've got on?".to_string()), Some(goodbye.clone())],
            )
            .await?
                == 0)
        {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "This is the Smithing cape",
                    "Trusted only with masters of metalworking",
                    "Like me",
                    "I see that you have also mastered smithing",
                    "I will sell you a Smithing cape for 99,000 coins",
                ],
            )
            .await?;
            if multi(cx, player, Some(n), &["Sounds fair", "No way"]).await? == 0 {
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 99000 {
                    mes(cx, &["Thurgo takes your coins"])?;
                    delay(cx, 3).await?;
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                        > ((-1) as i64)
                    {
                        mes(cx, &["And hands you a Smithing cape"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::SMITHING_CAPE.id(), 1)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Don't lose this", "This cape will allow you save some coal while smelting"],
                        )
                        .await?;
                    }
                } else {
                    npcsay(cx, Some(player), Some(n), &["Sorry mate, you don't have enough coins"]).await?;
                }
            }
        }
        Ok(())
    }
    pub async fn give_pie(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        mes(cx, &["Thurgo's eyes light up"])?;
        delay(cx, 3).await?;
        npcsay(cx, Some(player), Some(n), &["I'd never say no to a redberry pie"]).await?;
        npcsay(cx, Some(player), Some(n), &["It's great stuff"]).await?;
        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::REDBERRY_PIE.id(), Some(false))? {
            //should not happen here
            say(cx, Some(player), Some(n), &["Well that's too bad, because I don't have any"]).await?;
            mes(cx, &["Thurgo does not look impressed"])?;
            delay(cx, 3).await?;
        } else {
            // The pie taken with the line and the wait after, a deliberate deviation (design §2, U216).
            mes(cx, &["You hand over the pie"])?;
            // A removal that misses gives no stage, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::REDBERRY_PIE.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
            delay(cx, 3).await?;
            mes(cx, &["Thurgo eats the pie"])?;
            delay(cx, 3).await?;
            mes(cx, &["Thurgo pats his stomach"])?;
            delay(cx, 3).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["By Guthix that was good pie", "Anyone who makes pie like that has gotta be alright"],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn squire_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                -1 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hello friend",
                            "thanks for your help before",
                            "Vyvin never even realised it was a different sword",
                        ],
                    )
                    .await?;
                }
                0 => {
                    npcsay(cx, Some(player), Some(n), &["Hello I am the squire to Sir Vyvin"]).await?;
                    let mut option: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["And how is life as a squire?", "Wouldn't you prefer to be a squire for me?"],
                    )
                    .await?;
                    if option == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well Sir Vyvin is a good guy to work for",
                                "However I'm in a spot of trouble today",
                                "I've gone and lost Sir Vyvin's sword",
                            ],
                        )
                        .await?;
                        option = multi(
                            cx,
                            player,
                            Some(n),
                            &["Do you know where you lost it?", "I can make a new sword if you like", "Is he angry?"],
                        )
                        .await?;
                        if option == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Well now if I knew that", "It wouldn't be lost,now would it?"],
                            )
                            .await?;
                            Box::pin(self.squire_dialogue(cx, player, n, Squire::MAIN)).await?;
                        } else if option == 1 {
                            Box::pin(self.squire_dialogue(cx, player, n, Squire::NEW_SWORD)).await?;
                        } else if option == 2 {
                            Box::pin(self.squire_dialogue(cx, player, n, Squire::ANGRY)).await?;
                        }
                    } else if option == 1 {
                        npcsay(cx, Some(player), Some(n), &["No, sorry I'm loyal to Vyvin"]).await?;
                    }
                }
                1 | 2 | 3 => {
                    npcsay(cx, Some(player), Some(n), &["So how are you doing getting a sword?"]).await?;
                    say(cx, Some(player), Some(n), &["I'm still looking for Imcando dwarves"]).await?;
                }
                4 => {
                    npcsay(cx, Some(player), Some(n), &["So how are you doing getting a sword?"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["I've found an Imcando dwarf", "But he needs a picture of the sword before he can make it"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "A picture eh?",
                            "The only one I can think of is in a small portrait of Sir Vyvin's father",
                            "Sir Vyvin keeps it in a cupboard in his room I think",
                        ],
                    )
                    .await?;
                }
                5 | 6 => {
                    if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::FALADIAN_KNIGHTS_SWORD.id(),
                        Some(false),
                    )? {
                        say(cx, Some(player), Some(n), &["I have retrieved your sword for you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Thankyou, Thankyou", "I was seriously worried I'd have to own up to Sir Vyvin"],
                        )
                        .await?;
                        player.message(cx, Some("You give the sword to the squire"))?;
                        // The sword may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::FALADIAN_KNIGHTS_SWORD.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["So how are you doing getting a sword?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I've found a dwarf who will make the sword",
                                "I've just got to find the materials for it now",
                            ],
                        )
                        .await?;
                    }
                }
                _ => {}
            }
        }
        match c_id {
            Squire::MAIN => {
                let mut option: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Well do you know the vague area you lost it?",
                        "I can make a new sword if you like",
                        "Well the kingdom is fairly abundant with swords",
                        "Is he angry?",
                    ],
                )
                .await?;
                //do not send over
                if option == 0 {
                    say(cx, Some(player), Some(n), &["Well do you know the vague area you lost it in?"]).await?;
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::LOST_IT)).await?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["I can make a new sword if you like"]).await?;
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::NEW_SWORD)).await?;
                } else if option == 2 {
                    say(cx, Some(player), Some(n), &["Well the kingdom is fairly abundant with swords"]).await?;
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::ABUNDANT)).await?;
                } else if option == 3 {
                    say(cx, Some(player), Some(n), &["Is he angry?"]).await?;
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::ANGRY)).await?;
                }
            }
            Squire::LOST_IT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "No I was carrying it for him all the way from where he had it stored in Lumbridge",
                        "It must have slipped from my pack during the trip",
                        "And you know what people are like these days",
                        "Someone will have just picked it up and kept it for themselves",
                    ],
                )
                .await?;
                let option1: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I can make a new sword if you like",
                        "Well the kingdom is fairly abundant with swords",
                        "Well I hope you find it soon",
                    ],
                )
                .await?;
                if option1 == 0 {
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::NEW_SWORD)).await?;
                } else if option1 == 1 {
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::ABUNDANT)).await?;
                } else if option1 == 2 {
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::FIND_IT)).await?;
                }
            }
            Squire::NEW_SWORD => {
                npcsay(cx, Some(player), Some(n), &["Thanks for the offer", "I'd be surprised if you could though"])
                    .await?;
                Box::pin(self.squire_dialogue(cx, player, n, Squire::DWARF_CHAT)).await?;
            }
            Squire::ABUNDANT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Yes you can get bronze swords anywhere", "But this isn't any old sword"],
                )
                .await?;
                Box::pin(self.squire_dialogue(cx, player, n, Squire::DWARF_CHAT)).await?;
            }
            Squire::ANGRY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "He doesn't know yet",
                        "I was hoping I could think of something to do",
                        "Before he does find out",
                        "But I find myself at a loss",
                    ],
                )
                .await?;
                Box::pin(self.squire_dialogue(cx, player, n, Squire::MAIN)).await?;
            }
            Squire::FIND_IT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes me too",
                        "I'm not looking forward to telling Vyvin I've lost it",
                        "He's going to want it for the parade next week as well",
                    ],
                )
                .await?;
            }
            Squire::DWARF_CHAT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "The thing is,this sword is a family heirloom",
                        "It has been passed down through Vyvin's family for five generations",
                        "It was originally made by the Imcando Dwarves",
                        "Who were a particularly skilled tribe of dwarven smiths",
                        "I doubt anyone could make it in the style they do",
                    ],
                )
                .await?;
                let option11: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["So would these dwarves make another one?", "Well I hope you find it soon"],
                )
                .await?;
                if option11 == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I'm not a hundred percent sure the Imcando tribe exists anymore",
                            "I should think Reldo the palace librarian in Varrock will know",
                            "He has done a lot of research on the races of Runescape",
                            "I don't suppose you could try and track down the Imcando dwarves for me?",
                            "I've got so much work to do",
                        ],
                    )
                    .await?;
                    let option2: i32 =
                        multi(cx, player, Some(n), &["Ok I'll give it a go", "No I've got lots of mining work to do"])
                            .await?;
                    if option2 == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Thankyou very much", "As I say the best place to start should be with Reldo"],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                    }
                } else if option11 == 1 {
                    Box::pin(self.squire_dialogue(cx, player, n, Squire::FIND_IT)).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for KnightsSword {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::THE_KNIGHTS_SWORD);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("The Knight's sword".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.the_knights_sword.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_config(cx)?.influence_instead_qp(cx)? {
                player.message(cx, Some("Well done you have completed the sword quest"))?;
            } else {
                player.message(cx, Some("Well done you have completed the knight's sword quest"))?;
            }
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.the_knights_sword.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            Ok(())
        })
    }
}
impl OpLocTrigger for KnightsSword {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == KnightsSword::VYVINS_CUPBOARD_OPEN)
            || (obj.get_id(cx)? == KnightsSword::VYVINS_CUPBOARD_CLOSED))
            && (obj.get_y(cx)? == KnightsSword::CUPBOARD_Y))
            && (obj.get_x(cx)? == 318));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let n: Option<Npc> = player.get_world(cx)?.get_npc(cx, NpcId::SIR_VYVIN.id(), 316, 320, 2454, 2459)?;
            if (((obj.get_id(cx)? == KnightsSword::VYVINS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == KnightsSword::VYVINS_CUPBOARD_CLOSED))
                && (obj.get_y(cx)? == KnightsSword::CUPBOARD_Y))
                && (obj.get_x(cx)? == 318)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, KnightsSword::VYVINS_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, KnightsSword::VYVINS_CUPBOARD_CLOSED)?;
                } else {
                    if n.is_some() {
                        if !nn(&n)?.is_busy(cx)? {
                            npcsay(cx, Some(player), n, &["Hey what are you doing?", "That's my cupboard"]).await?;
                            mes(cx, &["Maybe you need to get someone to distract Sir Vyvin for you"])?;
                            delay(cx, 3).await?;
                        } else {
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PORTRAIT.id(), Some(false))?
                                || (player.get_quest_stage_quest_interface(cx, self.rc())? < 4)
                            {
                                player.message(cx, Some("There is just a load of junk in here"))?;
                                return Ok(());
                            }
                            player.message(cx, Some("You find a small portrait in here which you take"))?;
                            give(cx, Some(player), ItemId::PORTRAIT.id(), 1)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for KnightsSword {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::THURGO.id()) || (n.get_id(cx)? == NpcId::SQUIRE.id()))
            || (n.get_id(cx)? == NpcId::SIR_VYVIN.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::THURGO.id() {
                self.dwarf_dialogue(cx, player, n).await?;
            } else if n.get_id(cx)? == NpcId::SQUIRE.id() {
                self.squire_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::SIR_VYVIN.id() {
                self.vyvin_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
// Thrugo coords: 290 716
pub struct Squire {
    me: Weak<Squire>,
}
impl Squire {
    pub const ANGRY: i32 = 6;
    pub const DWARF_CHAT: i32 = 5;
    pub const ABUNDANT: i32 = 4;
    pub const FIND_IT: i32 = 3;
    pub const NEW_SWORD: i32 = 2;
    pub const LOST_IT: i32 = 1;
    pub const MAIN: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Squire>> {
        Ok(Rc::new_cyclic(|me| Squire { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Squire> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
