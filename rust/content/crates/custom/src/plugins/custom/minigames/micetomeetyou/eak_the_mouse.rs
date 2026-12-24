// Translated from fastrsc/content/plugins/custom/minigames/micetomeetyou/EakTheMouse.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_obj_trigger::UseObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::micetomeetyou::mice_quest_states::MiceQuestStates;

pub struct EakTheMouse {
    me: Weak<EakTheMouse>,
}
impl EakTheMouse {
    pub fn new(cx: &Cx) -> Result<Rc<EakTheMouse>> {
        Ok(Rc::new_cyclic(|me| EakTheMouse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<EakTheMouse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn eak_can_talk(cx: &Cx, player: Player) -> Result<bool> {
        let quest_stage: i32 = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
        return Ok((quest_stage >= MiceQuestStates::EAK_CAN_TALK) || (quest_stage == MiceQuestStates::COMPLETED));
    }
}
impl OpInvTrigger for EakTheMouse {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.mice_to_meet_you_event(cx)?
                && player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?
            {
                let quest_stage: i32 = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
                if EakTheMouse::eak_can_talk(cx, player)? {
                    match quest_stage {
                        MiceQuestStates::EAK_CAN_TALK => {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: We should go talk to Betty in Port Sarim"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: Hopefully she can help me get into Death's house"],
                            )?;
                        }
                        MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS => {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: We need to find those items for Betty"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: She needs 10 body runes, an eye of a newt"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: And you need to be wearing a wizard hat"])?;
                        }
                        MiceQuestStates::GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS => {
                            rune_script::mes(
                                cx,
                                &[
                                    "@yel@Eak the Mouse: It's very strange that Betty didn't even use the stuff you got her",
                                ],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: We still need to learn the spell from her though"],
                            )?;
                        }
                        MiceQuestStates::EAK_IS_IMMORTAL => {
                            rune_script::say(cx, &["How do you feel Eak?"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: I feel so strong and vibrant"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: I am ... among the immortals now..."])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: I can't feel any pain that I don't allow myself to feel..."],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::say(cx, &["wow"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Let's go back to Varrock"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: I should be able to sneak into Death's house now"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: Just take me to his front door, and I'll do the rest"],
                            )?;
                        }
                        MiceQuestStates::EAK_HAS_COMPLETED_RECON | MiceQuestStates::EAK_HAS_TOLD_PLAYER_RECON_INFO => {
                            let option: i32 = rune_script::multi(
                                cx,
                                &["What did you see in the house?", "What was that shriek?", "Nevermind"],
                            )
                            .await?;
                            if option == (-1) {
                                return Ok(());
                            }
                            if option == 1 {
                                rune_script::say(cx, &["What was that shriek?"]).await?;
                                rune_script::mes(cx, &["Eak starts to giggle"])?;
                                rune_script::delay(cx, 5).await?;
                                rune_script::mes(cx, &["@yel@Eak the Mouse: Believe it or not, that was Death!"])?;
                                rune_script::delay(cx, 5).await?;
                                rune_script::mes(cx, &["Eak is laughing so hard, they almost roll out of your hand"])?;
                                return Ok(());
                            } else if option == 2 {
                                rune_script::say(cx, &["Nevermind"]).await?;
                                return Ok(());
                            }
                            rune_script::say(cx, &["what did you see in the house?"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: I saw a couple of things in there"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: First thing I noticed is that it wasn't very big"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: I also saw there were a ton of pumpkins all over the floor"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Lastly, I saw a ton of bills past due"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: If you ask me, it looks like Death is hurting for money"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: That's why he's moved into the slums"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: We should go talk to Aggie like Betty said"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: Maybe she'll have an idea on how to get rid of him"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["Eak looks sad"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: I miss my rodent friends"])?;
                            rune_script::setvar(
                                cx,
                                "mice_to_meet_you",
                                MiceQuestStates::EAK_HAS_TOLD_PLAYER_RECON_INFO,
                            )?;
                        }
                        MiceQuestStates::AGGIE_HAS_GIVEN_PIE | MiceQuestStates::SCARED_DEATH_WITH_EAK => {
                            if rune_script::ifheld(cx, ItemId::PUMPKIN_PIE.id(), 1)? {
                                rune_script::mes(cx, &["@yel@Eak the Mouse: Let's get this pie over to Death!"])?;
                            } else {
                                rune_script::mes(
                                    cx,
                                    &[format!(
                                        "@yel@Eak the Mouse: {}... You didn't eat the pie, did you?",
                                        player.get_username(cx)?
                                    )
                                    .as_str()],
                                )?;
                                rune_script::delay(cx, 4).await?;
                                rune_script::mes(
                                    cx,
                                    &["@yel@Eak the Mouse: Now we have to go back to Aggie to get another one"],
                                )?;
                            }
                        }
                        MiceQuestStates::DEATH_CONSIDERS_PUMPKIN_PIE_SIDEGIG => {
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: Let's talk to Death and see if he's made up his mind"],
                            )?;
                        }
                        MiceQuestStates::UNLOCKED_DEATH_ISLAND => {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Let's visit Death on his island"])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: We need to find out if he's stopped killing rodents"],
                            )?;
                        }
                        MiceQuestStates::COMPLETED => {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: That's great we were able to help Death"])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: I can't wait for all the other rodents to return"],
                            )?;
                        }
                        _ => {}
                    }
                } else {
                    rune_script::mes(cx, &["@yel@Eak the Mouse: Squeak!"])?;
                }
            } else {
                // dialog for Eak after the event
                if player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))? {
                    let quest_stage: i32 = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
                    if EakTheMouse::eak_can_talk(cx, player)? {
                        let current_time: i64 = player.get_world(cx)?.wall_time(cx)? / 1000;
                        if current_time < 1641600000 {
                            // Jan 8th 2022
                            rune_script::say(cx, &["Merry Christmas Eak!"]).await?;
                            rune_script::mes(
                                cx,
                                &[format!("@yel@Eak the Mouse: Merry Christmas {}!", player.get_username(cx)?)
                                    .as_str()],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            let menu: i32 = rune_script::multi(
                                cx,
                                &[
                                    "Are you excited that your mouse friends are back?",
                                    "Are you excited that Santa is here?",
                                ],
                            )
                            .await?;
                            if menu == 0 {
                                rune_script::say(cx, &["Are you excited that your mouse friends are back?"]).await?;
                                rune_script::mes(
                                    cx,
                                    &["@yel@Eak the Mouse: I'm so relieved to have my friends back, honestly I am"],
                                )?;
                                rune_script::delay(cx, 5).await?;
                                rune_script::mes(
                                    cx,
                                    &["@yel@Eak the Mouse: All that paperwork Death had to put through"],
                                )?;
                                rune_script::delay(cx, 5).await?;
                                rune_script::mes(
                                    cx,
                                    &["@yel@Eak the Mouse: took a REALLY long time to be processed...!"],
                                )?;
                                rune_script::delay(cx, 3).await?;
                            } else if menu == 1 {
                                rune_script::say(cx, &["Are you excited that Santa is here?"]).await?;
                                rune_script::mes(cx, &["@yel@Eak the Mouse: Yes!!"])?;
                                rune_script::delay(cx, 5).await?;
                                if !player.get_cache(cx)?.has_key(cx, Some("eak_met_santa"))? {
                                    rune_script::mes(cx, &["@yel@Eak the Mouse: I would love to meet Santa"])?;
                                    rune_script::delay(cx, 5).await?;
                                } else {
                                    rune_script::mes(cx, &["@yel@Eak the Mouse: He said I'm a good mouse"])?;
                                    rune_script::delay(cx, 5).await?;
                                    rune_script::mes(cx, &["Eak beams"])?;
                                    rune_script::delay(cx, 5).await?;
                                    rune_script::mes(cx, &["@yel@Eak the Mouse: And that cheese was my favourite"])?;
                                    rune_script::delay(cx, 5).await?;
                                    rune_script::mes(
                                        cx,
                                        &["@yel@Eak the Mouse: Christmas is MUCH better than Halloween"],
                                    )?;
                                    rune_script::delay(cx, 5).await?;
                                }
                            }
                        } else {
                            // After Jan 8 2022
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: I could really go for a Pumpkin pie right now"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Maybe with some cheese on the side...?"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::say(cx, &["I'll see about that, Eak"]).await?;
                        }
                    } else {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Squeak!"])?;
                    }
                } else {
                    rune_script::mes(cx, &["@yel@Eak the Mouse: Squeak!"])?;
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id())
            && fastrsc_java::string::equals_ignore_case(&command, "talk"));
    }
}
impl UseInvTrigger for EakTheMouse {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item1.get_catalog_id(cx)? == item2.get_catalog_id(cx)? {
                rune_script::mes(cx, &["The two Eaks engage each other in excited conversation."])?;
                rune_script::delay(cx, 3).await?;
                rune_script::mes(cx, &["They're speaking in high pitched squeaks you can't understand"])?;
                return Ok(());
            }
            if player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))? {
                if !EakTheMouse::eak_can_talk(cx, player)? {
                    rune_script::mes(cx, &["Eak the Mouse: Squeek"])?;
                    return Ok(());
                }
            }
            let mut the_other_item: Item;
            if item1.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id() {
                the_other_item = item2;
            } else {
                the_other_item = item1;
            }
            'sw2: {
                match ItemId::get_by_id(cx, the_other_item.get_catalog_id(cx)?)? {
                    ItemId::COINS => {
                        rune_script::mes(
                            cx,
                            &[format!(
                                "Eak the Mouse: Oh come now {}, ... you don't have to pay me to be your friend!!",
                                player.get_username(cx)?
                            )
                            .as_str()],
                        )?;
                    }
                    ItemId::BOOTS => {
                        rune_script::mes(cx, &["Eak crawls into the boot."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["They look really happy inside"])?;
                    }
                    ItemId::CABBAGE => {
                        rune_script::mes(
                            cx,
                            &["Eak the Mouse: Gross! You really shouldn't pick that stuff you know."],
                        )?;
                    }
                    ItemId::EGG => {
                        rune_script::mes(
                            cx,
                            &[format!(
                                "Eak the Mouse: Thankyou {}, I will keep it warm and maybe it will hatch.",
                                player.get_username(cx)?
                            )
                            .as_str()],
                        )?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak wraps their body around the egg."])?;
                    }
                    ItemId::BUCKET => {
                        rune_script::mes(cx, &["Eak jumps into the bucket."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["They look really happy inside"])?;
                    }
                    ItemId::MILK => {
                        rune_script::mes(cx, &["Eak dives into the milk."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: Wonderful, a Milk bath. @cya@:-)"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: Aahh, I feel so refreshed."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: Uhm, hopefully you can still use the milk haha."])?;
                    }
                    ItemId::BUCKET_OF_WATER => {
                        rune_script::mes(cx, &["Eak dives into the bucket."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: I needed a bath, thanks!"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: Uhm, hopefully you can still use the water haha."])?;
                    }
                    ItemId::SPINACH_ROLL => {
                        rune_script::mes(cx, &["Eak the Mouse: Woah, where'd you get this?"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: It looks super rare"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(
                            cx,
                            &[format!("@yel@{}: It's actually not that rare", player.get_username(cx)?).as_str()],
                        )?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: Could I try a bite?"])?;
                        let spinach_roll_for_eak: i32 =
                            rune_script::multi(cx, &["Sure", "Ehmm... well, maybe it *is* kiiind of rare..."]).await?;
                        if spinach_roll_for_eak == 0 {
                            // give Eak spinach roll
                            rune_script::mes(cx, &[format!("@yel@{}: Sure", player.get_username(cx)?).as_str()])?;
                            rune_script::delay(cx, 3).await?;
                            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SPINACH_ROLL.id())? {
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SPINACH_ROLL.id())?))?
                                    > ((-1) as i64)
                                {
                                    rune_script::mes(cx, &["Eak eats the Spinach Roll..."])?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(cx, &["Eak the Mouse: Wow, I feel so strong!!"])?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(
                                        cx,
                                        &[format!("Eak the Mouse: Thankyou {}!", player.get_username(cx)?).as_str()],
                                    )?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(
                                        cx,
                                        &[
                                            "Eak the Mouse: It's a little weird tasting, but I feel so vibrant and healthy now",
                                        ],
                                    )?;
                                    break 'sw2;
                                }
                            }
                            rune_script::mes(cx, &[format!("@yel@{}: ...errr, is what I WOULD have said... but somehow my spinach roll went missing.", player.get_username(cx)?).as_str(), ])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: Why did this happen!!!"])?;
                        } else {
                            rune_script::mes(
                                cx,
                                &[format!(
                                    "@yel@{}: Ehmm... well, maybe it *is* kiiind of rare...",
                                    player.get_username(cx)?
                                )
                                .as_str()],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: I knew it!!"])?;
                        }
                    }
                    ItemId::BRONZE_DAGGER
                    | ItemId::IRON_DAGGER
                    | ItemId::STEEL_DAGGER
                    | ItemId::MITHRIL_DAGGER
                    | ItemId::ADAMANTITE_DAGGER
                    | ItemId::RUNE_DAGGER
                    | ItemId::DRAGON_DAGGER => {
                        rune_script::mes(cx, &["You give Eak the Dagger"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["They hold it in their mouth and give you a fierce look"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["It looks like Eak is ready to mess up some bad guys!"])?;
                    }
                    ItemId::POT => {
                        rune_script::mes(cx, &["Eak jumps into the pot."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["They look really happy inside"])?;
                    }
                    ItemId::POT_OF_FLOUR => {
                        rune_script::mes(cx, &["Eak jumps into the pot of flour."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak hops out and runs around in circles around you"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: Look, I'm leaving paw prints!!"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &[format!("@yel@{}: Very cool, Eak", player.get_username(cx)?).as_str()])?;
                    }
                    ItemId::BREAD => {
                        rune_script::mes(cx, &["Eak takes a small nibble of the bread."])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: I always liked this stuff, thankyou."])?;
                    }
                    ItemId::GRAPES => {
                        if player.get_cache(cx)?.has_key(cx, Some("eak_eaten_grapes"))? {
                            // Player has given Eak Grapes before
                            rune_script::mes(cx, &["Eak takes a grape off the bunch and bites in"])?;
                            rune_script::delay(cx, 3).await?;
                            match data_conversions::random(cx, 0, 5)? {
                                0 => {
                                    rune_script::mes(
                                        cx,
                                        &["Eak the Mouse: This grape is grape. I mean grape. I mean Great."],
                                    )?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(cx, &["Eak the Mouse: The grape is great. Uhmm, thanks"])?;
                                }
                                1 => {
                                    rune_script::mes(cx, &["Eak the Mouse: I grapely appreciate this, thankyou"])?;
                                }
                                3 | 4 => {
                                    rune_script::mes(
                                        cx,
                                        &["Eak the Mouse: I feel lucky that we are friends. Thank you."],
                                    )?;
                                }
                                _ => {
                                    rune_script::mes(cx, &["Eak the Mouse: I like grapes a lot. thankyou."])?;
                                }
                            }
                        } else {
                            // Eak has never had grapes!
                            rune_script::mes(cx, &["Eak sniffs the grapes"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(
                                cx,
                                &["Eak the Mouse: Is this food? it doesn't really smell like anything."],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &[format!("@yel@{}: They're grapes! You have to bite through the skin, then it's really sweet", player.get_username(cx)?).as_str(), ])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: Okay..."])?;
                            rune_script::delay(cx, 3).await?;
                            player.get_cache(cx)?.store(cx, Some("eak_eaten_grapes"), true)?;
                            rune_script::mes(cx, &["Eak holds one of the grapes with their paws and bites in"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: Oh!!! it's actually really good!!"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: Yes. I like grapes. Thankyou for sharing."])?;
                        }
                    }
                    ItemId::WOOL => {
                        rune_script::mes(cx, &["Eak the Mouse: This could make for some lovely bedding. Thankyou"])?;
                    }
                    ItemId::FISH_FOOD | ItemId::POISONED_FISH_FOOD => {
                        rune_script::mes(cx, &["Eak the Mouse: Uhm, I'm not a fish so I think I don't need this..."])?;
                    }
                    ItemId::CHEESE => {
                        rune_script::mes(cx, &["Eak is super stoked"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: A cheese? For me?"])?;
                        rune_script::delay(cx, 2).await?;
                        let cheese_for_eak: i32 =
                            rune_script::multi(cx, &["Yes Eak, cheese for you.", "My mistake, i need that cheese"])
                                .await?;
                        if cheese_for_eak == 0 {
                            // give Eak cheese
                            rune_script::mes(
                                cx,
                                &[format!("@yel@{}: Yes Eak, cheese for you.", player.get_username(cx)?).as_str()],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak squeaks excitedly and their eyes are filled with joy"])?;
                            rune_script::delay(cx, 3).await?;
                            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CHEESE.id())? {
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::CHEESE.id())?))?
                                    > ((-1) as i64)
                                {
                                    rune_script::mes(cx, &["They eat the entire cheese in one bite"])?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(cx, &["Eak the Mouse: What?... isn't that how you eat too?"])?;
                                    break 'sw2;
                                }
                            }
                            rune_script::mes(
                                cx,
                                &[format!(
                                    "@yel@{}: uhm, actually... where did my cheese go... oh no...",
                                    player.get_username(cx)?
                                )
                                .as_str()],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: Why did this happen!!!"])?;
                        } else {
                            rune_script::mes(
                                cx,
                                &[format!("@yel@{}: My mistake, i need that cheese", player.get_username(cx)?)
                                    .as_str()],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Eak the Mouse: oh... ok..."])?;
                        }
                    }
                    ItemId::TINDERBOX => {
                        rune_script::mes(
                            cx,
                            &["Eak the Mouse: I think you should put me down before you try to light me on fire."],
                        )?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(
                            cx,
                            &[format!("@yel@{}: What? I would never?", player.get_username(cx)?).as_str()],
                        )?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(
                            cx,
                            &["Eak the Mouse: Well I don't know what else you'd put that thing near me for."],
                        )?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: I certainly don't want to live in it."])?;
                    }
                    ItemId::PUMPKIN_PIE | ItemId::HALF_A_PUMPKIN_PIE => {
                        rune_script::mes(cx, &["Eak jumps into the pie"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["and eats a little bit"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: This is actually really good stuff!"])?;
                    }
                    ItemId::WHITE_PUMPKIN_PIE | ItemId::HALF_A_WHITE_PUMPKIN_PIE => {
                        rune_script::mes(cx, &["Eak jumps into the pie"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["and eats a little bit"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: It's just as tasty as orange pumpkin pie"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Eak the Mouse: but a bit less appetizing looking...!!"])?;
                    }
                    _ => {
                        rune_script::mes(cx, &["Eak the Mouse: wow thanks, but i have no idea what to do with this."])?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok((item1.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id())
            || (item2.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id()));
    }
}
impl UseNpcTrigger for EakTheMouse {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let interaction: NpcInteraction = NpcInteraction::NPC_TALK_TO;
            if npc.get_id(cx)? == NpcId::GERTRUDE.id() {
                NpcInteraction::set_interactions(cx, Some(npc), Some(player), interaction)?;
                rune_script::npcsay(cx, &["AAAAAAAAAAAAAAAAAAAAAA"]).await?;
                rune_script::delay(cx, 3).await?;
                rune_script::mes(cx, &["Both Gertrude and Eak are very startled"])?;
            // TODO: could have more dialogue here
            } else if (((npc.get_id(cx)? == NpcId::RAT_LVL8.id())
                || (npc.get_id(cx)? == NpcId::RAT_WITCHES_POTION.id()))
                || (npc.get_id(cx)? == NpcId::RAT_LVL13.id()))
                || (npc.get_id(cx)? == NpcId::RAT_WMAZEKEY.id())
            {
                if player.get_cache(cx)?.has_key(cx, Some("restore_friends_sidequest"))? {
                    let quest_state: i32 = player.get_cache(cx)?.get_int(cx, "restore_friends_sidequest")?;
                    match quest_state {
                        1 | 2 => {
                            // Eak found friends
                            rune_script::mes(cx, &["@yel@Eak the Mouse: squeak!!!"])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(cx, &["Eak jumps out to embrace their lost friend"])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(cx, &["the mice are nuzzling each other affectionately"])?;
                            rune_script::delay(cx, 6).await?;
                            rune_script::mes(cx, &["after a while, Eak returns to you"])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: I'm so glad they're okay"])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::say(cx, &["Me too, Eak"]).await?;
                            // Kept as an Integer, a deliberate deviation (design §2, U155).
                            player.get_cache(cx)?.set(cx, "restore_friends_sidequest", 3)?;
                        }
                        3 => {
                            // Eak found friends previously
                            rune_script::mes(
                                cx,
                                &[
                                    "Eak and their friend engage in an exchange of high pitched squeaks you can't understand.",
                                ],
                            )?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(cx, &["They seem really excited to be talking to each other"])?;
                        }
                        _ => {
                            player.get_cache(cx)?.store(cx, Some("found_friends_no_sidequest"), true)?;
                        }
                    }
                } else {
                    rune_script::mes(
                        cx,
                        &["Eak and their friend engage in an exchange of high pitched squeaks you can't understand."],
                    )?;
                    rune_script::delay(cx, 4).await?;
                    rune_script::mes(cx, &["They seem really excited to be talking to each other"])?;
                    player.get_cache(cx)?.store(cx, Some("found_friends_no_sidequest"), true)?;
                }
            } else if npc.get_id(cx)? == NpcId::ESTER.id() {
                NpcInteraction::set_interactions(cx, Some(npc), Some(player), interaction)?;
                if player.get_cache(cx)?.has_key(cx, Some("restore_friends_sidequest"))? {
                    let quest_state: i32 = player.get_cache(cx)?.get_int(cx, "restore_friends_sidequest")?;
                    match quest_state {
                        1 => {
                            rune_script::npcsay(cx, &["Have you talked to Death about your friends yet?"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Yes!"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: He says they should be back soon"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: and it just takes time for paperwork to go through..."],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            if !nn(&config(cx)?)?.mice_to_meet_you_event(cx)? {
                                rune_script::mes(
                                    cx,
                                    &[
                                        "@yel@Eak the Mouse: It's been a while since then. I wonder if there's been any movement on that paperwork...?",
                                    ],
                                )?;
                            }
                            return Ok(());
                        }
                        2 => {
                            rune_script::npcsay(cx, &["Have you talked to Death about your friends yet?"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Yes!"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &[
                                    "@yel@Eak the Mouse: He says they should be back and I had ought to go looking for them",
                                ],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(cx, &["Well I hope you find them soon then"]).await?;
                            return Ok(());
                        }
                        3 => {
                            rune_script::npcsay(cx, &["Have you talked to Death about your friends yet?"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Yes!"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: And there was paperwork involved and time and waiting"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: But they're back and I'm so glad."])?;
                            return Ok(());
                        }
                        _ => {
                            rune_script::npcsay(cx, &["Have you talked to Death about your friends yet?"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: not yet"])?;
                            return Ok(());
                        }
                    }
                } else {
                    rune_script::npcsay(cx, &["what a cute mousey"]).await?;
                    rune_script::npcsay(cx, &["do you have any wisdom, o mousey?"]).await?;
                    if EakTheMouse::eak_can_talk(cx, player)? {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: After all my rat and mouse friends were killed"])?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(
                            cx,
                            &["@yel@Eak the Mouse: It took me quite a while to rebuild my sanity again"],
                        )?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: You can be going along in life"])?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(
                            cx,
                            &["@yel@Eak the Mouse: and then something can come along and just kind of destroy you"],
                        )?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: shatter your very foundation."])?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(
                            cx,
                            &[
                                "@yel@Eak the Mouse: And it's through no fault of your own, but life has a habit of doing that.",
                            ],
                        )?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: But the other thing I can share is that,"])?;
                        rune_script::delay(cx, 4).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: you can recover from that. There is a tomorrow."])?;
                        rune_script::delay(cx, 7).await?;
                        rune_script::npcsay(cx, &["That is a really heavy and deep wisdom."]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("found_friends_no_sidequest"))? {
                            if (player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?
                                == MiceQuestStates::UNLOCKED_DEATH_ISLAND)
                                || (player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?
                                    == MiceQuestStates::COMPLETED)
                            {
                                rune_script::npcsay(cx, &["I bet if you talk to death, he could restore your friends"])
                                    .await?;
                                rune_script::mes(cx, &["@yel@Eak the Mouse: I may try that, thankyou"])?;
                                // Kept as an Integer, a deliberate deviation (design §2, U155).
                                player.get_cache(cx)?.set(cx, "restore_friends_sidequest", 0)?;
                            }
                        } else {
                            rune_script::npcsay(
                                cx,
                                &["The healing process was undoubtedly aided by the return of your friends"],
                            )
                            .await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Undoubtedly."])?;
                            rune_script::delay(cx, 4).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: But they're back and I'm so glad."])?;
                        }
                    } else {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: squeak"])?;
                    }
                    return Ok(());
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id());
    }
}
impl UseObjTrigger for EakTheMouse {
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem, my_item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Player has used Tinderbox on GroundItem Eak the Mouse...
            rune_script::mes(cx, &["Are you sure you want to do that?"])?;
            let last_chance_to_not_be_terrible: i32 =
                rune_script::multi(cx, &["Yes", "omg no of course i don't jeez what was I thinking"]).await?;
            if last_chance_to_not_be_terrible == 0 {
                thinkbubble(cx, Some(Item::new(cx, ItemId::TINDERBOX.id())?))?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You attempt to light Eak the Mouse on fire"),
                )?;
                rune_script::delay(cx, 3).await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Eak is very upset, but manages to run away when they see what you're doing"),
                )?;
                rune_script::delay(cx, 3).await?;
                player.get_cache(cx)?.store(cx, Some("terrible_person_burn_eak"), true)?;
                player.player_server_message(cx, MessageType::QUEST, Some("You are a terrible person."))?;
                item.remove(cx)?; // Eak runs away safely
            } else {
                if EakTheMouse::eak_can_talk(cx, player)? {
                    rune_script::mes(cx, &["Eak the Mouse: Hey!! I'm down here!! you accidentally dropped me!"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["Eak the Mouse: ... stop looking at me weird and pick me up!!"])?;
                } else {
                    rune_script::mes(cx, &["Eak looks up at you concerned"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: squeak...!"])?;
                }
            }
            Ok(())
        })
    }
    fn block_use_obj(&self, cx: &Cx, player: Player, item: GroundItem, my_item: Item) -> Result<bool> {
        return Ok(
            (item.get_id(cx)? == ItemId::EAK_THE_MOUSE.id()) && (my_item.get_catalog_id(cx)? == ItemId::TINDERBOX.id())
        );
    }
}
impl UsePlayerTrigger for EakTheMouse {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::mes(cx, &["Eak the Mouse: oh come now, let's not bother them."])?;
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id());
    }
}
