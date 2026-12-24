// Translated from fastrsc/content/plugins/custom/minigames/micetomeetyou/Death.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::minigames::micetomeetyou::mice_quest_states::MiceQuestStates;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Death` that are no constants, one set per world.
pub struct DeathStatics {
    pub door_location: Field<Point>,
    pub death_house_max: Field<Point>,
    pub death_house_min: Field<Point>,
    pub death_island_coords: Field<Point>,
    pub death_farmhouse_max: Field<Point>,
    pub death_farmhouse_min: Field<Point>,
}
impl Statics for DeathStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_door_location: Point;
        #[allow(unused_mut)]
        let mut st_death_house_max: Point;
        #[allow(unused_mut)]
        let mut st_death_house_min: Point;
        #[allow(unused_mut)]
        let mut st_death_island_coords: Point;
        #[allow(unused_mut)]
        let mut st_death_farmhouse_max: Point;
        #[allow(unused_mut)]
        let mut st_death_farmhouse_min: Point;
        st_door_location = Point::new(cx, 115, 532)?;
        st_death_house_max = Point::new(cx, 117, 535)?;
        st_death_house_min = Point::new(cx, 114, 532)?;
        st_death_island_coords = Point::new(cx, 975, 169)?;
        st_death_farmhouse_max = Point::new(cx, 976, 166)?;
        st_death_farmhouse_min = Point::new(cx, 973, 162)?;
        Ok(DeathStatics {
            door_location: Field::new(st_door_location),
            death_house_max: Field::new(st_death_house_max),
            death_house_min: Field::new(st_death_house_min),
            death_island_coords: Field::new(st_death_island_coords),
            death_farmhouse_max: Field::new(st_death_farmhouse_max),
            death_farmhouse_min: Field::new(st_death_farmhouse_min),
        })
    }
}
pub struct Death {
    me: Weak<Death>,
}
impl Death {
    pub fn new(cx: &Cx) -> Result<Rc<Death>> {
        Ok(Rc::new_cyclic(|me| Death { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Death> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn bed_teleport(cx: &Cx, player: Player) -> Result<bool> {
        let mut quest_stage: i32 = 0;
        if player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))? {
            quest_stage = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
        }
        if (quest_stage == MiceQuestStates::COMPLETED) || (quest_stage == MiceQuestStates::UNLOCKED_DEATH_ISLAND) {
            rune_script::mes(cx, &["There seems to be a portal under the bed."])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["Would you like to teleport to Death Island?"])?;
            rune_script::delay(cx, 3).await?;
            let option: i32 = rune_script::multi(cx, &["Yes", "No"]).await?;
            if option == 0 {
                rune_script::setcoord(cx, Some(cx.statics::<DeathStatics>()?.death_island_coords.get()))?;
                rune_script::teleport(cx)?;
                rune_script::mes(cx, &["Welcome to Death's Farm"])?;
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl OpBoundTrigger for Death {
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.mice_to_meet_you_event(cx)?
                && player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?
            {
                let quest_stage: i32 = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
                match quest_stage {
                    MiceQuestStates::TALKED_TO_HETTY => {
                        rune_script::mes(
                            cx,
                            &["As you approach the door, you feel an odd power emanating from within"],
                        )?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["You are about to knock on the door when you notice movement"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["You look down, and see a cute little mouse"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["It looks like it wants you to pick it up"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["It seem to be very weak"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["You pick up the little mouse"])?;
                        rune_script::give(cx, ItemId::EAK_THE_MOUSE.id(), 1)?;
                        rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::RECEIVED_EAK)?;
                        rune_script::delay(cx, 5).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Maybe you should take the mouse back to Hetty"),
                        )?;
                        rune_script::delay(cx, 5).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("she could use its tail in her potions"),
                        )?;
                        return Ok(());
                    }
                    MiceQuestStates::RECEIVED_EAK | MiceQuestStates::NEED_ASH_TO_ENCHANT => {
                        rune_script::mes(cx, &["You raise your hand to knock on the door"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Little mouse: SQUEAK!!!"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["The mouse squirms around"])?;
                        if rune_script::ifstatabove(cx, skill::hits(cx)?.id(cx)?, 1)? {
                            rune_script::delay(cx, 5).await?;
                            player.damage(cx, 1)?;
                            rune_script::mes(cx, &["And bites you!"])?;
                            rune_script::say(cx, &["Ouch!"]).await?;
                        }
                        return Ok(());
                    }
                    MiceQuestStates::EAK_CAN_TALK
                    | MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS
                    | MiceQuestStates::GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS => {
                        rune_script::mes(cx, &["You raise your hand to knock on the door"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: WE CAN'T GO IN THERE!!!"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: We have to go talk to Betty in Port Sarim"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: I'll die if we go in there now..."])?;
                        return Ok(());
                    }
                    MiceQuestStates::EAK_IS_IMMORTAL => {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Just slip me under the door"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(
                            cx,
                            &["@yel@Eak the Mouse: It will only take me a minute to search the place"],
                        )?;
                        return Ok(());
                    }
                    MiceQuestStates::EAK_HAS_COMPLETED_RECON => {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Hey! Don't you want to know what I saw?"])?;
                        return Ok(());
                    }
                    MiceQuestStates::EAK_HAS_TOLD_PLAYER_RECON_INFO => {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: You don't have to go in there..."])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: We should go tell Aggie what I saw"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::say(cx, &["Why Aggie?"]).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Betty said she's an idea of what to do"])?;
                        return Ok(());
                    }
                    _ => {
                        do_door(cx, obj, player)?;
                        return Ok(());
                    }
                }
            } else {
                do_door(cx, obj, player)?;
            }
            Ok(())
        })
    }
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((player.get_config(cx)?.mice_to_meet_you_event(cx)?
            && (nn(&obj.get_location(cx)?)?.get_x(cx)?
                == cx.statics::<DeathStatics>()?.door_location.get().get_x(cx)?))
            && (nn(&obj.get_location(cx)?)?.get_y(cx)?
                == cx.statics::<DeathStatics>()?.door_location.get().get_y(cx)?));
    }
}
impl TakeObjTrigger for Death {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, ground_item: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if rune_script::ifnearnpc(cx, NpcId::DEATH.id())? {
                rune_script::npcsay(cx, &["Do not touch my pumpkins!"]).await?;
                rune_script::mes(cx, &["You hear Death mutter: @yel@they're all I have left"])?;
            } else {
                // This shouldn't happen, but just in case
                rune_script::mes(cx, &["A strange power prevents you from picking up the pumpkin."])?;
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, ground_item: GroundItem) -> Result<bool> {
        return Ok(((((ground_item.get_id(cx)? == ItemId::PUMPKIN.id())
            && (nn(&ground_item.get_location(cx)?)?.get_x(cx)?
                >= cx.statics::<DeathStatics>()?.death_house_min.get().get_x(cx)?))
            && (nn(&ground_item.get_location(cx)?)?.get_y(cx)?
                >= cx.statics::<DeathStatics>()?.death_house_min.get().get_y(cx)?))
            && (nn(&ground_item.get_location(cx)?)?.get_x(cx)?
                <= cx.statics::<DeathStatics>()?.death_house_max.get().get_x(cx)?))
            && (nn(&ground_item.get_location(cx)?)?.get_y(cx)?
                <= cx.statics::<DeathStatics>()?.death_house_max.get().get_y(cx)?));
    }
}
impl TalkNpcTrigger for Death {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let deaths: i32 = player.get_deaths(cx)?;
            let mut quest_stage: i32 = MiceQuestStates::NOT_STARTED;
            if player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))? {
                quest_stage = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
            }
            // This is the Varrock Death
            if (((nn(&npc.get_location(cx)?)?.get_x(cx)?
                >= cx.statics::<DeathStatics>()?.death_house_min.get().get_x(cx)?)
                && (nn(&npc.get_location(cx)?)?.get_y(cx)?
                    >= cx.statics::<DeathStatics>()?.death_house_min.get().get_y(cx)?))
                && (nn(&npc.get_location(cx)?)?.get_x(cx)?
                    <= cx.statics::<DeathStatics>()?.death_house_max.get().get_x(cx)?))
                && (nn(&npc.get_location(cx)?)?.get_y(cx)?
                    <= cx.statics::<DeathStatics>()?.death_house_max.get().get_y(cx)?)
            {
                if nn(&config(cx)?)?.mice_to_meet_you_event(cx)?
                    && ((quest_stage >= MiceQuestStates::AGGIE_HAS_GIVEN_PIE)
                        && (quest_stage < MiceQuestStates::UNLOCKED_DEATH_ISLAND))
                {
                    if !rune_script::ifheld(cx, ItemId::EAK_THE_MOUSE.id(), 1)? {
                        rune_script::mes(cx, &["Oh no! You seem to have lost Eak!"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Maybe you should go back to Hetty"])?;
                        rune_script::mes(cx, &["And see if she knows where to find them"])?;
                        return Ok(());
                    }
                    if quest_stage == MiceQuestStates::DEATH_CONSIDERS_PUMPKIN_PIE_SIDEGIG {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Have you thought about it enough?"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Yes I have",
                                "I think I'm going to do it",
                                "In fact, I will take out the loan right now",
                            ],
                        )
                        .await?;
                        rune_script::setcoord(cx, Some(cx.statics::<DeathStatics>()?.door_location.get()))?; // This should be a good spot to spawn the guy
                        rune_script::addnpc(cx, NpcId::LOAN_OFFICER.id())?;
                        rune_script::ifnearnpc(cx, NpcId::LOAN_OFFICER.id())?;
                        rune_script::npcsay(cx, &["Hello sir", "I hear you wanted to apply for a loan"]).await?;
                        rune_script::ifnearnpc(cx, NpcId::DEATH.id())?;
                        rune_script::npcsay(cx, &["Yes", "And YOU WILL GIVE ME THE LOAN"]).await?;
                        rune_script::ifnearnpc(cx, NpcId::LOAN_OFFICER.id())?;
                        rune_script::npcsay(cx, &["But of course, sir", "Just sign these forms"]).await?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::delnpc(cx)?;
                        rune_script::ifnearnpc(cx, NpcId::DEATH.id())?;
                        rune_script::npcsay(cx, &["Well, looks like I've...", "Bought the farm!"]).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: That was fast"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Congratulations"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::npcsay(cx, &["Yes", "Let me take you there to show you around"]).await?;
                        rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::UNLOCKED_DEATH_ISLAND)?;
                        rune_script::setcoord(cx, Some(cx.statics::<DeathStatics>()?.death_island_coords.get()))?;
                        rune_script::teleport(cx)?;
                        return Ok(());
                    }
                    rune_script::npcsay(cx, &["Hello, human", "Why have you entered my home?"]).await?;
                    let mut option: i32 = rune_script::multi(
                        cx,
                        &[
                            "Why are you in Varrock?",
                            "Why are you killing all the rodents?",
                            "We have a suggestion for you",
                            "Just looking around",
                        ],
                    )
                    .await?;
                    if (option == (-1)) || (option == 3) {
                        return Ok(());
                    }
                    if quest_stage == MiceQuestStates::AGGIE_HAS_GIVEN_PIE {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I do not care what you have to say",
                                "You are an insect to me",
                                "Now leave, before I smite you",
                            ],
                        )
                        .await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: Well that's not very nice"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::npcsay(cx, &["What is that?!"]).await?;
                        rune_script::say(cx, &["This is Eak the Mouse"]).await?;
                        rune_script::npcsay(
                            cx,
                            &["How are they still alive in my presence!", "Keep them away from me!"],
                        )
                        .await?;
                        rune_script::mes(cx, &["Despite having a skeletal face..."])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["You can tell that Death is frightened of Eak"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::npcsay(cx, &["Keep them away from me", "And I will answer your questions"])
                            .await?;
                        rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::SCARED_DEATH_WITH_EAK)?;
                        return Ok(());
                    } else if quest_stage == MiceQuestStates::SCARED_DEATH_WITH_EAK {
                        if option == 0 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "If you must know",
                                    "I ran into some financial troubles",
                                    "People just aren't dying as much as they used to",
                                    "So I don't bring home as much money",
                                ],
                            )
                            .await?;
                            if deaths == 0 {
                                rune_script::npcsay(cx, &["You've been so rude as to never die at all, for example"])
                                    .await?;
                            } else if deaths == 1 {
                                rune_script::npcsay(cx, &["You've been so rude as to only die once, for example"])
                                    .await?;
                            } else if deaths >= 10 {
                                rune_script::npcsay(
                                    cx,
                                    &[Some(format!("You've been an exception, dying an amazing {} times.", deaths))],
                                )
                                .await?;
                                rune_script::npcsay(cx, &["Thanks for that, but it still wasn't enough"]).await?;
                            } else {
                                rune_script::npcsay(
                                    cx,
                                    &[Some(format!("You've only died {} times, for example", deaths))],
                                )
                                .await?;
                            }
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Anyway, I couldn't keep up on my property taxes",
                                    "And my parents kicked me out of their house",
                                    "They think I'm too lazy",
                                    "So I had to move here because it's all I could afford",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if option == 1 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Rodents disgust me",
                                    "They are sooo creepy!",
                                    "I cannot stand the way they scurry around the place",
                                    "It's unbefitting of a guardian of Guthix to live among rodents",
                                    "So I just decided to just get rid of them all",
                                    "I'm surprised that your little friend is able to survive",
                                    "I assume you've been to see the witches.",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if option == 2 {
                            rune_script::npcsay(cx, &["What do you mean?"]).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: We think we have a way for you to get out of poverty"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            if !rune_script::ifheld(cx, ItemId::PUMPKIN_PIE.id(), 1)? {
                                rune_script::mes(
                                    cx,
                                    &[format!(
                                        "@yel@Eak the Mouse: But it seems like {} has eaten it",
                                        player.get_username(cx)?
                                    )
                                    .as_str()],
                                )?;
                                rune_script::delay(cx, 5).await?;
                                rune_script::mes(cx, &["@yel@Eak the Mouse: ..."])?;
                                rune_script::delay(cx, 3).await?;
                                rune_script::mes(cx, &["Eak sighs"])?;
                                rune_script::delay(cx, 5).await?;
                                rune_script::mes(cx, &["@yel@Eak the Mouse: We'll be back"])?;
                                return Ok(());
                            }
                            rune_script::mes(cx, &["@yel@Eak the Mouse: When I was in here earlier-"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(cx, &["You were the one that was in my house earlier?"]).await?;
                            rune_script::mes(cx, &["If Death had a face, he would probably look disgusted"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &[
                                    "@yel@Eak the Mouse: As I was saying, I noticed that you had a lot of worthless pumpkins",
                                ],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Just lying around, collecting dust"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(cx, &["They're my only possessions"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Right..."])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: What if you take those pumpkins..."])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["Eak nudges you and you give the pumpkin pie to Death"])?;
                            // The pie may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                            if !rune_script::ifheld(cx, ItemId::PUMPKIN_PIE.id(), 1)? {
                                return Ok(());
                            }
                            rune_script::remove(cx, ItemId::PUMPKIN_PIE.id(), 1)?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: And turned them into pies!"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["Death takes the pie and tastes it"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(
                                cx,
                                &["This is", "AMAZING!!!", "I could sell tons of these", "How do you make them?"],
                            )
                            .await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Well first, what's your cooking level?"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(cx, &["51"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Nice"])?;
                            rune_script::say(cx, &["Nice"]).await?;
                            rune_script::npcsay(cx, &["Thankyou"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Alright then, all you need is a pie crust,"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: An egg, some milk"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: And of course a pumpkin"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(cx, &["Uh oh"]).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: What's wrong?"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(
                                cx,
                                &["I don't have any eggs or milk", "Like I said, these pumpkins are all I've got"],
                            )
                            .await?;
                            rune_script::mes(cx, &["Eak thinks for a moment"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Why don't you buy a farm!"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: You can take out a loan from the bank to afford it"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::mes(cx, &["@yel@Eak the Mouse: It would be a great investment"])?;
                            rune_script::delay(cx, 5).await?;
                            rune_script::npcsay(cx, &["I need a moment to think about this..."]).await?;
                            rune_script::setvar(
                                cx,
                                "mice_to_meet_you",
                                MiceQuestStates::DEATH_CONSIDERS_PUMPKIN_PIE_SIDEGIG,
                            )?;
                            return Ok(());
                        }
                    }
                }
                // Default dialog when event isn't running/quest complete
                rune_script::npcsay(cx, &["Hello", "Don't touch any of my things"]).await?;
                // Unless we've done the quest, Death isn't interested in saying anything more
                if (quest_stage == MiceQuestStates::COMPLETED)
                    || (quest_stage == MiceQuestStates::UNLOCKED_DEATH_ISLAND)
                {
                    let mut option: i32 = rune_script::multi(
                        cx,
                        &["What are you still doing here?", "Could you please take me to your farm?"],
                    )
                    .await?;
                    if option == 0 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I'm just packing up the rest of my things",
                                "It shouldn't take long",
                                "As you can see, I don't have very many things",
                            ],
                        )
                        .await?;
                    } else if option == 1 {
                        rune_script::npcsay(cx, &["Alright then"]).await?;
                        rune_script::mes(cx, &["Death makes a swishing movement with his scythe"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::setcoord(cx, Some(cx.statics::<DeathStatics>()?.death_island_coords.get()))?;
                        rune_script::teleport(cx)?;
                    }
                }
            } else {
                // This should be the code for Death Island Death
                if quest_stage == MiceQuestStates::UNLOCKED_DEATH_ISLAND {
                    rune_script::npcsay(cx, &["Hello", "Thanks for suggesting I open this business", "This is great"])
                        .await?;
                    let mut option: i32 =
                        rune_script::multi(cx, &["This is a nice place", "What about the mice?", "Goodbye"]).await?;
                    if (option == (-1)) || (option == 2) {
                        return Ok(());
                    } else if option == 0 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Thank you",
                                "Don't know what I'd be doing without you and Eak",
                                "probably still slumming in Varrock",
                                "Who knew pumpkin pies would be so lucrative?",
                            ],
                        )
                        .await?;
                        return Ok(());
                    } else if option == 1 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Even though you still might see me in Varrock from time to time",
                                "I'll just be grabbing my things that I still need to move over here",
                                "But yes, I've stopped killing all the rodents",
                                "They'll probably start showing up again pretty soon",
                                "By the way, I want you to take these pies for having helped me",
                            ],
                        )
                        .await?;
                        rune_script::mes(cx, &["Death hands you two freshly-baked Pumpkin pies"])?;
                        rune_script::give(cx, ItemId::PUMPKIN_PIE.id(), 2)?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["They smell great"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["You have completed the Mice to Meet You miniquest"])?;
                        player.get_cache(cx)?.set(cx, "mice_to_meet_you", MiceQuestStates::COMPLETED)?;
                        return Ok(());
                    }
                }
                // This should be for Death on death island after the quest
                rune_script::npcsay(cx, &["Hello, welcome to my farm", "What can I help you with?"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("restore_friends_sidequest"))? {
                    match player.get_cache(cx)?.get_int(cx, "restore_friends_sidequest")? {
                        0 => {
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: Actually I wanted to talk more about my friends you killed?"],
                            )?;
                            rune_script::delay(cx, 5).await?;
                            if nn(&config(cx)?)?.mice_to_meet_you_event(cx)? {
                                rune_script::npcsay(
                                    cx,
                                    &["I see. I'll return them to life soon. These things take time."],
                                )
                                .await?;
                                rune_script::npcsay(cx, &["There's no special power I used to kill them"]).await?;
                                rune_script::npcsay(cx, &["But un-killing them is a lot of paperwork"]).await?;
                                // Kept as an Integer, a deliberate deviation (design §2, U155).
                                player.get_cache(cx)?.set(cx, "restore_friends_sidequest", 1)?;
                                rune_script::mes(
                                    cx,
                                    &["@yel@Eak the Mouse: I'm sincerely looking forward to the return of my friends"],
                                )?;
                            } else {
                                rune_script::npcsay(
                                    cx,
                                    &["Sure. I put in the paperwork to undo my ... extraneous rodent genocide..."],
                                )
                                .await?;
                                rune_script::npcsay(
                                    cx,
                                    &["and it's been some time since then, so it should have gone through by now."],
                                )
                                .await?;
                                rune_script::npcsay(cx, &["You might have to just go looking for them"]).await?;
                                // Kept as an Integer, a deliberate deviation (design §2, U155).
                                player.get_cache(cx)?.set(cx, "restore_friends_sidequest", 2)?;
                            }
                            return Ok(());
                        }
                        1 => {
                            rune_script::mes(
                                cx,
                                &["@yel@Eak the Mouse: has there been any movement on the paper work?"],
                            )?;
                            if nn(&config(cx)?)?.mice_to_meet_you_event(cx)? {
                                rune_script::npcsay(cx, &["No. not yet. Anything else I can help with?"]).await?;
                            } else {
                                rune_script::npcsay(cx, &["Yes actually, it should have gone through by now."]).await?;
                                rune_script::npcsay(cx, &["You might have to just go looking for them"]).await?;
                                // Kept as an Integer, a deliberate deviation (design §2, U155).
                                player.get_cache(cx)?.set(cx, "restore_friends_sidequest", 2)?;
                            }
                        }
                        _ => {}
                    }
                }
                let mut option: i32 = rune_script::multi(
                    cx,
                    &["How has business been?", "I'd like to buy a pumpkin pie please", "Goodbye"],
                )
                .await?;
                if (option == 2) || (option == (-1)) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "It has been going very well",
                            "Thank you for asking",
                            "The pie business is, at least",
                            "The grim reaping is still not doing too well",
                        ],
                    )
                    .await?;
                    if deaths == 0 {
                        rune_script::npcsay(cx, &["You're not helping at all, having never died."]).await?;
                    } else if deaths == 1 {
                        rune_script::npcsay(cx, &["You've only died once, after all"]).await?;
                    } else if deaths >= 10 {
                        rune_script::npcsay(
                            cx,
                            &[Some(format!("Thanks for your continued support. You've died {} times.", deaths))],
                        )
                        .await?;
                    } else {
                        rune_script::npcsay(cx, &[Some(format!("You've only died {} times, after all", deaths))])
                            .await?;
                    }
                } else if option == 1 {
                    rune_script::npcsay(cx, &["Sure I'll sell you a pie for 20,000 coins"]).await?;
                    option = rune_script::multi(cx, &["That's way too expensive", "Alright then", "No thanks"]).await?;
                    if (option == (-1)) || (option == 2) {
                        return Ok(());
                    } else if option == 1 {
                        if rune_script::ifheld(cx, ItemId::COINS.id(), 20000)? {
                            rune_script::mes(cx, &["You hand Death the money"])?;
                            rune_script::remove(cx, ItemId::COINS.id(), 20000)?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Death hands you a pie"])?;
                            rune_script::give(cx, ItemId::PUMPKIN_PIE.id(), 1)?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(cx, &["Thanks for doing business", "Enjoy!"]).await?;
                        } else {
                            rune_script::mes(cx, &["You don't have enough money"])?;
                            return Ok(());
                        }
                    } else if option == 0 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I have to pay off my loan somehow",
                                "I'm not going to just hand out any more of them for free",
                                "Besides, pumpkins are basically worthless",
                                "You can just make your own",
                                "Come back when you actually do want to buy a pie",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::DEATH.id());
    }
}
impl UseBoundTrigger for Death {
    fn on_use_bound<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        game_object: GameObject,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.mice_to_meet_you_event(cx)?
                && player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?
            {
                match player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")? {
                    MiceQuestStates::EAK_IS_IMMORTAL => {
                        rune_script::mes(cx, &["You bend down and slip Eak under the door"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["And you wait..."])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["After a few moments, you hear something that sounds like a shriek"])?;
                        if rune_script::ifnearnpc(cx, NpcId::DEATH.id())? {
                            rune_script::npcsay(cx, &["EEK! A MOUSE!"]).await?;
                        }
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["Eak comes scurrying out from under the door"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["You pick them back up"])?;
                        rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::EAK_HAS_COMPLETED_RECON)?;
                    }
                    MiceQuestStates::EAK_HAS_COMPLETED_RECON | MiceQuestStates::EAK_HAS_TOLD_PLAYER_RECON_INFO => {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: I was just in there...!"])?;
                    }
                    MiceQuestStates::AGGIE_HAS_GIVEN_PIE => {
                        rune_script::mes(cx, &["@yel@Eak the Mouse: It's okay, he won't kill you"])?;
                        rune_script::delay(cx, 5).await?;
                        rune_script::mes(cx, &["@yel@Eak the Mouse: I think"])?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_use_bound(&self, cx: &Cx, player: Player, game_object: GameObject, item: Item) -> Result<bool> {
        return Ok(((player.get_config(cx)?.mice_to_meet_you_event(cx)?
            && (game_object.get_x(cx)? == cx.statics::<DeathStatics>()?.door_location.get().get_x(cx)?))
            && (game_object.get_y(cx)? == cx.statics::<DeathStatics>()?.door_location.get().get_y(cx)?))
            && (item.get_catalog_id(cx)? == ItemId::EAK_THE_MOUSE.id()));
    }
}
