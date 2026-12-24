// Translated from fastrsc/content/plugins/authentic/quests/free/PiratesTreasure.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct PiratesTreasure {
    me: Weak<PiratesTreasure>,
}
impl PiratesTreasure {
    pub const HECTORS_CHEST_OPEN: i32 = 186;
    pub const HECTORS_CHEST_CLOSED: i32 = 187;
    pub fn new(cx: &Cx) -> Result<Rc<PiratesTreasure>> {
        Ok(Rc::new_cyclic(|me| PiratesTreasure { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PiratesTreasure> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn frank_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(cx, Some(player), Some(n), &["Arrrh Matey"]).await?;
                let choice: i32 =
                    multi(cx, player, Some(n), &["I'm in search of treasure", "Arrrh", "Do you want to trade?"])
                        .await?;
                if choice == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Arrrh treasure you be after eh?",
                            "Well I might be able to tell you where to find some.",
                            "For a price",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["What sort of price?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well for example if you can get me a bottle of rum",
                            "Not just any rum mind",
                            "I'd like some rum brewed on Karamja island",
                            "There's no rum like Karamja rum",
                        ],
                    )
                    .await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                } else if choice == 1 {
                    npcsay(cx, Some(player), Some(n), &["Arrrh"]).await?;
                } else if choice == 2 {
                    npcsay(cx, Some(player), Some(n), &["No, I've got nothing to trade"]).await?;
                }
            }
            1 => {
                npcsay(cx, Some(player), Some(n), &["Arrrh Matey", "Have Ye brought some rum for yer old mate Frank"])
                    .await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KARAMJA_RUM.id())? {
                    say(cx, Some(player), Some(n), &["No not yet"]).await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["Yes I've got some"]).await?;
                // The rum may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KARAMJA_RUM.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["Frank happily takes the rum"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Now a deals a deal, I'll tell ye about the treasure",
                        "I used to serve under a pirate captain called One Eyed Hector",
                        "Hector was a very succesful pirate and became very rich",
                        "but about a year ago we were boarded by the Royal Asgarnian Navy",
                        "Hector was killed along with many of the crew",
                        "I was one of the few to escape",
                        "And I escaped with this",
                    ],
                )
                .await?;
                // The key with the line and the wait after, a deliberate deviation (design §2, U216).
                mes(cx, &["Frank hands you a key"])?;
                give(cx, Some(player), ItemId::CHEST_KEY.id(), 1)?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "This is Hector's key",
                        "I believe it opens his chest",
                        "In his old room in the blue moon inn in Varrock",
                        "With any luck his treasure will be in there",
                    ],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["Ok thanks, I'll go and get it", "So why didn't you ever get it?"])
                        .await?;
                if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I'm not allowed in the blue moon inn", "Apparently I'm a drunken trouble maker"],
                    )
                    .await?;
                }
            }
            2 => {
                npcsay(cx, Some(player), Some(n), &["Arrrh Matey"]).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CHEST_KEY.id(), None)?
                    || nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::CHEST_KEY.id())?
                {
                    npcsay(cx, Some(player), Some(n), &["Arrrh Matey"]).await?;
                    let menu1: i32 = multi(cx, player, Some(n), &["Arrrh", "Do you want to trade?"]).await?;
                    if menu1 == 0 {
                        npcsay(cx, Some(player), Some(n), &["Arrrh"]).await?;
                    } else if menu1 == 1 {
                        npcsay(cx, Some(player), Some(n), &["No I've got nothing to trade"]).await?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["I seem to have lost my chest key"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Arrr silly you", "Fortunatly I took the precaution to have another one made"],
                    )
                    .await?;
                    mes(cx, &["Frank hands you a chest key"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::CHEST_KEY.id(), 1)?;
                }
            }
            3 | -1 => {
                npcsay(cx, Some(player), Some(n), &["Arrrh Matey"]).await?;
                let menu2: i32 = multi(cx, player, Some(n), &["Arrrh", "Do you want to trade?"]).await?;
                if menu2 == 0 {
                    npcsay(cx, Some(player), Some(n), &["Arrrh"]).await?;
                } else if menu2 == 1 {
                    npcsay(cx, Some(player), Some(n), &["No I've got nothing to trade"]).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn luthas_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            if !player.get_cache(cx)?.has_key(cx, Some("bananas"))? {
                npcsay(cx, Some(player), Some(n), &["Hello I'm Luthas, I run the banana plantation here"]).await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Could you offer me employment on your plantation?",
                        "That customs officer is annoying isn't she?",
                    ],
                )
                .await?;
                if choice == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Yes, I can sort something out",
                            "Yes there's a crate outside ready for loading up on the ship",
                            "If you could fill it up with bananas",
                            "I'll pay you 30 gold",
                        ],
                    )
                    .await?;
                    player.get_cache(cx)?.set(cx, "bananas", 0)?;
                } else if choice == 1 {
                    Box::pin(self.luthas_dialogue(cx, player, n, Luthas::ANNOYING)).await?;
                }
            } else {
                if player.get_cache(cx)?.get_int(cx, "bananas")? >= 10 {
                    say(cx, Some(player), Some(n), &["I've filled a crate with bananas"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Well done here is your payment"]).await?;
                    player.message(cx, Some("Luthas hands you 30 coins"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 30)?))?;
                    if player.get_cache(cx)?.has_key(cx, Some("bananas"))? {
                        player.get_cache(cx)?.remove(cx, Some("bananas"))?;
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("rum_in_crate"))? {
                        player.get_cache(cx)?.remove(cx, Some("rum_in_crate"))?;
                    }
                    if !player.get_cache(cx)?.has_key(cx, Some("rum_delivered"))? {
                        player.get_cache(cx)?.store(cx, Some("rum_delivered"), true)?;
                    }
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Will you pay me for another crate full?",
                            "Thankyou, I'll be on my way",
                            "So where are these bananas going to be delivered to?",
                            "That customs officer is annoying isn't she?",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        player.get_cache(cx)?.set(cx, "bananas", 0)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes certainly",
                                "If you go outside you should see the old crate has been loaded on to the ship",
                                "and there is another empty crate in it's place",
                            ],
                        )
                        .await?;
                    } else if choice == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I sell them to Wydin who runs a grocery store in Port Sarim"],
                        )
                        .await?;
                    } else if choice == 3 {
                        Box::pin(self.luthas_dialogue(cx, player, n, Luthas::ANNOYING)).await?;
                    }
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["Have you completed your task yet?"]).await?;
                let choice: i32 =
                    multi(cx, player, Some(n), &["What did I have to do again?", "No, the crate isn't full yet"])
                        .await?;
                if choice == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "There's a crate outside ready for loading up on the ship",
                            "If you could fill it up with bananas",
                            "I'll pay you 30 gold",
                        ],
                    )
                    .await?;
                } else if choice == 1 {
                    npcsay(cx, Some(player), Some(n), &["Well come back when it is"]).await?;
                }
            }
        }
        match c_id {
            Luthas::ANNOYING => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well I know her pretty well",
                        "She doesn't cause me any trouble any more",
                        "She doesn't even search my export crates any more",
                        "She knows they only contain bananas",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for PiratesTreasure {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::PIRATES_TREASURE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Pirate's treasure".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.pirates_treasure.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // 2 Quest Points
            // 450 coins
            // Gold ring
            // Emerald
            give(cx, Some(player), ItemId::GOLD_RING.id(), 1)?;
            give(cx, Some(player), ItemId::EMERALD.id(), 1)?;
            give(cx, Some(player), ItemId::COINS.id(), 450)?;
            player.message(cx, Some("Well done you have completed the pirate treasure quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.pirates_treasure.get().reward(cx)?;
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
            player.update_quest_stage_quest_interface_i32(cx, self.rc(), -1)?;
            Ok(())
        })
    }
}
impl OpLocTrigger for PiratesTreasure {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 182) || (obj.get_id(cx)? == 185));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                182 => {
                    let mut s: String = "".to_string();
                    if player.get_cache(cx)?.has_key(cx, Some("bananas"))? {
                        let b: i32 = player.get_cache(cx)?.get_int(cx, "bananas")?;
                        if b == 0 {
                            s = "The crate is completely empty".to_string();
                        } else if b < 10 {
                            s = "the crate is partially full of bananas".to_string();
                        } else {
                            s = "The crate is full of bananas".to_string();
                        }
                    } else {
                        s = "The crate is completely empty".to_string();
                    }
                    player.message(cx, Some(&s))?;
                }
                185 => {
                    if player.get_cache(cx)?.has_key(cx, Some("rum_delivered"))?
                        && player.get_cache(cx)?.get_boolean(cx, Some("rum_delivered"))?
                    {
                        mes(cx, &["There are a lot of bananas in the crate"])?;
                        delay(cx, 3).await?;
                        // The rum with its line and the wait after, and the banana's menu with its line,
                        // a deliberate deviation (design §2, U216).
                        mes(cx, &["You find your bottle of rum in amoungst the bananas"])?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::KARAMJA_RUM.id())?))?;
                        player.get_cache(cx)?.remove(cx, Some("rum_delivered"))?;
                        delay(cx, 3).await?;
                    }
                    mes(cx, &["Do you want to take a banana?"])?;
                    let wantabanana: i32 = multi_player_strs(cx, player, &["Yes", "No"]).await?;
                    if wantabanana == 0 {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BANANA.id())?))?;
                        player.player_server_message(cx, MessageType::QUEST, Some("you take a banana"))?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for PiratesTreasure {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::REDBEARD_FRANK.id()) || (n.get_id(cx)? == NpcId::LUTHAS.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::LUTHAS.id() {
                self.luthas_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::REDBEARD_FRANK.id() {
                self.frank_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for PiratesTreasure {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((((item.get_catalog_id(cx)? == ItemId::BANANA.id()) && (obj.get_id(cx)? == 182))
            || ((item.get_catalog_id(cx)? == ItemId::KARAMJA_RUM.id()) && (obj.get_id(cx)? == 182)))
            || ((item.get_catalog_id(cx)? == ItemId::CHEST_KEY.id())
                && (obj.get_id(cx)? == PiratesTreasure::HECTORS_CHEST_CLOSED)))
            || ((item.get_catalog_id(cx)? == ItemId::SPADE.id()) && (obj.get_id(cx)? == 188)));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((item.get_catalog_id(cx)? == ItemId::BANANA.id()) && (obj.get_id(cx)? == 182))
                && (obj.get_y(cx)? == 711)
            {
                if player.get_cache(cx)?.has_key(cx, Some("bananas"))? {
                    if player.get_cache(cx)?.get_int(cx, "bananas")? >= 10 {
                        player.message(cx, Some("the crate is already full"))?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.remove(cx, Some(item))? > ((-1) as i64) {
                        player.message(cx, Some("you put a banana in the crate"))?;
                        player.get_cache(cx)?.set(cx, "bananas", player.get_cache(cx)?.get_int(cx, "bananas")? + 1)?;
                    }
                } else {
                    player.message(cx, Some("I have no reason to do that"))?;
                }
            } else if ((item.get_catalog_id(cx)? == ItemId::KARAMJA_RUM.id()) && (obj.get_id(cx)? == 182))
                && (player.get_quest_stage_quest_interface(cx, self.rc())? > 0)
            {
                if player.get_cache(cx)?.has_key(cx, Some("bananas"))? {
                    if player.get_carried_items(cx)?.remove(cx, Some(item))? > ((-1) as i64) {
                        player.message(cx, Some("You stash the rum in the crate"))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("rum_in_crate"))? {
                            player.get_cache(cx)?.store(cx, Some("rum_in_crate"), true)?;
                        }
                    }
                }
            } else if (item.get_catalog_id(cx)? == ItemId::CHEST_KEY.id())
                && (obj.get_id(cx)? == PiratesTreasure::HECTORS_CHEST_CLOSED)
            {
                player.message(cx, Some("You unlock the chest"))?;
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        PiratesTreasure::HECTORS_CHEST_OPEN,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                player.get_world(cx)?.delayed_spawn_object(
                    cx,
                    obj.get_loc(cx)?,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
                )?;
                mes(cx, &["All that is in the chest is a message"])?;
                delay(cx, 3).await?;
                mes(cx, &["You take the message from the chest"])?;
                delay(cx, 3).await?;
                mes(cx, &["It says dig just behind the south bench in the park"])?;
                // The key taken with the last line, a deliberate deviation (design §2, U216). A key gone by then gives no stage;
                // the stage comes with the key.
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHEST_KEY.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                delay(cx, 3).await?;
            } else if (item.get_catalog_id(cx)? == ItemId::SPADE.id()) && (obj.get_id(cx)? == 188) {
                // It is authentic to not be able to activate spade to dig here. activate spade also produces no message.
                if player.get_quest_stage_quest_interface(cx, self.rc())? != 3 {
                    mes(cx, &["It seems a shame to dig up these nice flowers for no reason"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                let wyson: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WYSON_THE_GARDENER.id(), 20)?;
                let mut dig: bool = false;
                if wyson.is_some() {
                    nn(&wyson)?.get_update_flags(cx)?.set_chat_message(
                        cx,
                        Some(ChatMessage::new(
                            cx,
                            wyson.map(Into::into),
                            "Hey leave off my flowers",
                            Some(player.into()),
                        )?),
                    )?;
                    delay(cx, 2).await?;
                    nn(&wyson)?.set_chasing(cx, Some(player))?;
                    let start: i64 = player.get_world(cx)?.game_time(cx)?;
                    while !player.in_combat(cx)? {
                        if (player.get_world(cx)?.game_time(cx)? - start) > 2000 {
                            dig = true;
                            break;
                        }
                        delay_none(cx).await?;
                    }
                } else {
                    dig = true;
                }
                if dig {
                    mes(cx, &["You dig a hole in the ground"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You find a little bag of treasure"])?;
                    delay(cx, 3).await?;
                    player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
                }
            }
            Ok(())
        })
    }
}
pub struct Frank {
    me: Weak<Frank>,
}
impl Frank {
    pub const TREASURE: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Frank>> {
        Ok(Rc::new_cyclic(|me| Frank { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Frank> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Luthas {
    me: Weak<Luthas>,
}
impl Luthas {
    pub const ANNOYING: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Luthas>> {
        Ok(Rc::new_cyclic(|me| Luthas { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Luthas> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
