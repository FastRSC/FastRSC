// Translated from fastrsc/content/plugins/custom/minigames/estersbunnies/Bunny.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Bunny {
    me: Weak<Bunny>,
    pub bunny_map: Field<Map<BunnyEnum, i32>>,
}
impl Bunny {
    pub fn new(cx: &Cx) -> Result<Rc<Bunny>> {
        #[allow(unused_mut)]
        let mut this_bunny_map: Map<BunnyEnum, i32> = {
            let made = Map::hash();
            made.put(BunnyEnum::MUSA_POINT, ItemId::RABBITS_FOOT_ONE.id());
            made.put(BunnyEnum::LUMBRIDGE, ItemId::RABBITS_FOOT_TWO.id());
            made.put(BunnyEnum::AL_KHARID, ItemId::RABBITS_FOOT_THREE.id());
            made.put(BunnyEnum::DRAYNOR_MANOR, ItemId::RABBITS_FOOT_FOUR.id());
            made.put(BunnyEnum::ICE_MOUNTAIN, ItemId::RABBITS_FOOT_FIVE.id());
            made
        };
        Ok(Rc::new_cyclic(|me| Bunny { me: me.clone(), bunny_map: Field::new(this_bunny_map) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Bunny> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn give_foot(&self, cx: &Cx, player: Player, bunny: Option<BunnyEnum>) -> Result<()> {
        rune_script::mes(cx, &["The bunny grabs its foot..."])?;
        rune_script::delay(cx, 3).await?;
        rune_script::mes(cx, &["And pulls it right off its body!"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::give(cx, nn(&self.bunny_map.get().get(&nn(&bunny)?))?, 1)?;
        // Change the quest stage if the player has all the feet
        if (((rune_script::ifheld(cx, ItemId::RABBITS_FOOT_ONE.id(), 1)?
            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_TWO.id(), 1)?)
            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_THREE.id(), 1)?)
            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FOUR.id(), 1)?)
            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FIVE.id(), 1)?
        {
            player.get_cache(cx)?.set(cx, "esters_bunnies", 3)?;
        } else {
            // Change the stage to 2 so that we know we at least got 1 foot
            player.get_cache(cx)?.set(cx, "esters_bunnies", 2)?;
        }
        rune_script::mes(cx, &["The bunny hands you its foot"])?;
        rune_script::delay(cx, 3).await?;
        Ok(())
    }
    pub fn get_which_bunny(&self, cx: &Cx, npc: Npc) -> Result<Option<BunnyEnum>> {
        if (((npc.get_x(cx)? >= 278) && (npc.get_x(cx)? <= 298)) && (npc.get_y(cx)? >= 688)) && (npc.get_y(cx)? <= 708)
        {
            return Ok(Some(BunnyEnum::MUSA_POINT));
        }
        if (((npc.get_x(cx)? >= 149) && (npc.get_x(cx)? <= 169)) && (npc.get_y(cx)? >= 647)) && (npc.get_y(cx)? <= 667)
        {
            return Ok(Some(BunnyEnum::LUMBRIDGE));
        }
        if (((npc.get_x(cx)? >= 59) && (npc.get_x(cx)? <= 79)) && (npc.get_y(cx)? >= 611)) && (npc.get_y(cx)? <= 631) {
            return Ok(Some(BunnyEnum::AL_KHARID));
        }
        if (((npc.get_x(cx)? >= 222) && (npc.get_x(cx)? <= 231)) && (npc.get_y(cx)? >= 535)) && (npc.get_y(cx)? <= 546)
        {
            return Ok(Some(BunnyEnum::DRAYNOR_MANOR));
        }
        if (((npc.get_x(cx)? >= 282) && (npc.get_x(cx)? <= 302)) && (npc.get_y(cx)? >= 462)) && (npc.get_y(cx)? <= 482)
        {
            return Ok(Some(BunnyEnum::ICE_MOUNTAIN));
        }
        return Ok(None);
    }
    pub async fn event_over(&self, cx: &Cx) -> Result<()> {
        rune_script::say(cx, &["Hello", "Why have you come back to Ester's house?"]).await?;
        rune_script::npcsay(
            cx,
            &[
                "We have finished contemplating the universe",
                "We decided to come back so that we can be together",
                "Now we can discuss the multiverse",
            ],
        )
        .await?;
        if rune_script::multi(cx, &["What are the answers to the universe then?", "Sounds interesting, have fun"])
            .await?
            == 0
        {
            rune_script::npcsay(cx, &["the answer to life the universe and everything", "Is forty..."]).await?;
            rune_script::delay(cx, 3).await?;
            rune_script::npcsay(cx, &["seven"]).await?;
            rune_script::delay(cx, 3).await?;
            rune_script::say(cx, &["What?"]).await?;
            rune_script::mes(cx, &["The bunny will say no more"])?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Bunny {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if self.block_talk_npc(cx, player, npc)? {
                rune_script::nodefault(cx)?;
                rune_script::npcsay(cx, &["Hello there human"]).await?;
                if !nn(&config(cx)?)?.esters_bunnies_event(cx)? {
                    self.event_over(cx).await?;
                    return Ok(());
                }
                // Just return if the quest is over
                if player.get_cache(cx)?.get_int(cx, "esters_bunnies")? == (-1) {
                    return Ok(());
                }
                // Figure out which bunny we're talking to.
                let bunny: Option<BunnyEnum> = self.get_which_bunny(cx, npc)?;
                let options: List<String> = List::new();
                let you_can_talk: String = "You can talk?".to_string();
                let why_did_you_run: String = "Why did you run away?".to_string();
                let why_did_you_leave_riddles: String =
                    "Why did you leave riddles that lead to your location?".to_string();
                let i_need_foot: String = "I need one of your feet, please".to_string();
                let come_with_me: String = "You need to come with me back to Ester".to_string();
                options.add(you_can_talk.clone());
                options.add(why_did_you_run.clone());
                options.add(why_did_you_leave_riddles.clone());
                // TODO Fix this condition for next year. Bunnies should not give the comeWithMe option if the player already has the foot.
                if (player.get_cache(cx)?.get_int(cx, "esters_bunnies")? > 1)
                    && (!rune_script::ifheld(cx, nn(&self.bunny_map.get().get(&nn(&bunny)?))?, 1)?)
                {
                    options.add(i_need_foot.clone());
                } else {
                    options.add(come_with_me.clone());
                }
                let option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
                if option == (-1) {
                    return Ok(());
                }
                if you_can_talk == options.get(option)?.as_str() {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Yes of course I can",
                            "Didn't Ester tell you we were magical bunnies?",
                            "Actually, it would be just like her to forget something like that",
                        ],
                    )
                    .await?;
                } else if why_did_you_run == options.get(option)?.as_str() {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Since you're here, I assume that you talked to Ester",
                            "She doesn't really provide stimulating conversation",
                            "So I came out here to contemplate the universe",
                        ],
                    )
                    .await?;
                } else if why_did_you_leave_riddles == options.get(option)?.as_str() {
                    rune_script::npcsay(
                        cx,
                        &[
                            "We knew that Ester wouldn't be able to solve them",
                            "And her husband hasn't been out of the house in years",
                            "We figured that anyone who could solve the riddles",
                            "Would actually be worth talking to",
                        ],
                    )
                    .await?;
                } else if i_need_foot == options.get(option)?.as_str() {
                    rune_script::npcsay(cx, &["Sure, here you go"]).await?;
                    self.give_foot(cx, player, bunny).await?;
                    rune_script::say(cx, &["Thank you"]).await?;
                } else if come_with_me == options.get(option)?.as_str() {
                    rune_script::npcsay(cx, &["No, I will not come back with you", "I like it too much here."]).await?;
                    let choice: i32 = rune_script::multi(
                        cx,
                        &[
                            "I'm bringing your foot back to Ester one way or another",
                            "She needs your lucky foot for her enchantment",
                            "Please?",
                        ],
                    )
                    .await?;
                    if (choice == 0) || (choice == 1) {
                        rune_script::npcsay(cx, &["Oh wait", "All you need is my foot?", "Here, take it"]).await?;
                        self.give_foot(cx, player, bunny).await?;
                        rune_script::say(cx, &["Are you okay!?"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Sure, I'm magic",
                                "Didn't hurt at all!",
                                "I would still ask that you please try not to lose it",
                            ],
                        )
                        .await?;
                        rune_script::say(cx, &["If you say so...", "Thanks"]).await?;
                    } else if choice == 2 {
                        rune_script::npcsay(cx, &["No thankyou"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::BUNNY.id()) && player.get_cache(cx)?.has_key(cx, Some("esters_bunnies"))?);
    }
}
java_enum!(BunnyEnum { MUSA_POINT, LUMBRIDGE, AL_KHARID, DRAYNOR_MANOR, ICE_MOUNTAIN });
impl BunnyEnum {}
