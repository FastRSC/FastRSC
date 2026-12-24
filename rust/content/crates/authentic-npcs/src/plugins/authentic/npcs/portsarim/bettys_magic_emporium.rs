// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/BettysMagicEmporium.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::micetomeetyou::mice_quest_states::MiceQuestStates;

pub struct BettysMagicEmporium {
    me: Weak<BettysMagicEmporium>,
    pub shop: Field<Option<Shop>>,
}
impl BettysMagicEmporium {
    pub fn new(cx: &Cx) -> Result<Rc<BettysMagicEmporium>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| BettysMagicEmporium { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BettysMagicEmporium> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if nn(&world)?.get_server(cx)?.get_config(cx)?.based_config_data(cx)? >= 46 {
                Some(Shop::new(
                    cx,
                    false,
                    6000,
                    100,
                    75,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::FIRE_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::WATER_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::AIR_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::EARTH_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::MIND_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::BODY_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::EYE_OF_NEWT.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::BLUE_WIZARDSHAT.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BLACK_WIZARDSHAT.id(), 1)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    6000,
                    100,
                    75,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::FIRE_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::WATER_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::AIR_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::EARTH_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::MIND_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::BODY_RUNE.id(), 30)?,
                        Item::new_i32_i32(cx, ItemId::EYE_OF_NEWT.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::BLUE_WIZARDSHAT.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BLACK_WIZARDSHAT.id(), 1)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
    pub async fn mice_to_meet_you(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if !rune_script::ifheld(cx, ItemId::EAK_THE_MOUSE.id(), 1)? {
            rune_script::mes(cx, &["Oh no! You seem to have lost Eak!"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["Maybe you should go back to Hetty"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["And see if she knows where to find them"])?;
            return Ok(());
        }
        if rune_script::ifvar(cx, "mice_to_meet_you", MiceQuestStates::EAK_CAN_TALK)? {
            rune_script::mes(cx, &["Betty starts when you mention her sister"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::npcsay(cx, &["My sister?", "Tell her I'll pay her back next week"]).await?;
            if rune_script::multi(cx, &["What?", "Uh okay"]).await? == (-1) {
                return Ok(());
            }
            rune_script::npcsay(cx, &["Oh", "Aggie didn't send you to collect the money I owe her?"]).await?;
            rune_script::mes(cx, &["Betty lets out a long sigh"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::npcsay(cx, &["Alright then, what do you need?"]).await?;
            if rune_script::multi(cx, &["I need to enchant this mouse", "Nothing, nevermind"]).await? != 0 {
                return Ok(());
            }
            rune_script::say(
                cx,
                &["Hetty said that you've been working on a way to protect rodents", "from Death's magic"],
            )
            .await?;
            rune_script::mes(cx, &["You show Eak to Betty"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["@yel@Eak the Mouse: Hello!"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::npcsay(
                cx,
                &["Oh yes", "I'm pretty sure I've got it all figured out", "Only thing I'm missing is the ingredients"],
            )
            .await?;
            let mut option: i32 =
                rune_script::multi(cx, &["Of course you are", "I could help you gather them"]).await?;
            if option == 0 {
                rune_script::mes(cx, &["Betty continues talking as though she didn't hear you"])?;
                rune_script::delay(cx, 3).await?;
            } else if option == 1 {
                rune_script::npcsay(cx, &["Excellent"]).await?;
            } else {
                return Ok(());
            }
            rune_script::npcsay(
                cx,
                &[
                    "It's quite technicall really",
                    "But you bring me the ingredients, and I'll teach it to you",
                    "All I'll need is 10 body runes,",
                    "1 eye of a newt,",
                    "And you'll need to be wearing a wizardshat",
                ],
            )
            .await?;
            option = rune_script::multi(cx, &["Alright then", "Hang on, don't you sell all those things?"]).await?;
            if (option < 0) || (option > 1) {
                return Ok(());
            } else if option == 0 {
                rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS)?;
                return Ok(());
            } else if option == 1 {
                rune_script::npcsay(
                    cx,
                    &["Ah, would you look at that?", "It seems that I do", "How convenient for you"],
                )
                .await?;
                rune_script::say(cx, &["Can't we just use what you already have in stock?"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Don't be ridiculous!",
                        "I'm not going to use my merchandise",
                        "Times are tough enough as it is without rat tails",
                    ],
                )
                .await?;
                option = rune_script::multi(
                    cx,
                    &[
                        "But this is to stop Death from killing all the rats...!",
                        "How much do you really owe your sister...",
                    ],
                )
                .await?;
                if option == 0 {
                    rune_script::npcsay(cx, &["I need the money"]).await?;
                } else if option == 1 {
                    rune_script::npcsay(cx, &["Not much"]).await?;
                } else {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &["I bought a bunch of black dyes for my wizardshats and if I don't pay her soon"],
                )
                .await?;
                rune_script::npcsay(cx, &["she's likely to turn me into frog..."]).await?;
                rune_script::say(cx, &["Alright, I'll pay"]).await?;
                rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS)?;
                return Ok(());
            }
        } else if rune_script::ifvar(cx, "mice_to_meet_you", MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS)? {
            if rune_script::ifheld(cx, ItemId::BODY_RUNE.id(), 10)?
                && rune_script::ifheld(cx, ItemId::EYE_OF_NEWT.id(), 1)?
            {
                if self.is_holding_hat(cx)? {
                    rune_script::npcsay(
                        cx,
                        &["It looks like you have everything", "But you need to be wearing the hat for the spell"],
                    )
                    .await?;
                    return Ok(());
                }
                let hat_type: i32 = self.is_wearing_hat(cx, player)?;
                if hat_type != (-1) {
                    rune_script::say(cx, &["I have everything that you asked for"]).await?;
                    rune_script::npcsay(cx, &["Good, good!"]).await?;
                    if hat_type == ItemId::BLACK_WIZARDSHAT.id() {
                        rune_script::npcsay(cx, &["And such good taste in fashion too"]).await?;
                    }
                    rune_script::mes(cx, &["You hand Betty the runes and eye"])?;
                    // The runes or the eye may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                    if (!rune_script::ifheld(cx, ItemId::BODY_RUNE.id(), 10)?)
                        || (!rune_script::ifheld(cx, ItemId::EYE_OF_NEWT.id(), 1)?)
                    {
                        return Ok(());
                    }
                    rune_script::remove(cx, ItemId::EYE_OF_NEWT.id(), 1)?;
                    rune_script::remove(cx, ItemId::BODY_RUNE.id(), 10)?;
                    rune_script::setvar(
                        cx,
                        "mice_to_meet_you",
                        MiceQuestStates::GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS,
                    )?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["She takes them and puts them away in a drawer"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::say(cx, &["Don't we need those for the spell?"]).await?;
                    rune_script::npcsay(cx, &["Don't worry about it, my sweet"]).await?;
                    self.mice_spell(cx, player, npc).await?;
                    return Ok(());
                }
            }
            rune_script::npcsay(
                cx,
                &[
                    "It doesn't look like you have everything yet",
                    "I can't teach you the spell unless you bring everything I've asked for",
                ],
            )
            .await?;
            rune_script::npcsay(
                cx,
                &["All I'll need is 10 body runes,", "1 eye of a newt,", "And you'll need to be wearing a wizardshat"],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn mice_spell(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if !rune_script::ifheld(cx, ItemId::EAK_THE_MOUSE.id(), 1)? {
            rune_script::mes(cx, &["Oh no! You seem to have lost Eak!"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["Maybe you should go back to Hetty"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["And see if she knows where to find them"])?;
            return Ok(());
        }
        rune_script::npcsay(
            cx,
            &[
                "I will now teach you how to cast the spell",
                "This spell is very powerful, evil magic",
                "Are you ready?",
            ],
        )
        .await?;
        let mut option: i32 =
            rune_script::multi(cx, &["I was born ready", "As ready as I'll ever be", "I need a moment to prepare"])
                .await?;
        if (option == 2) || (option == (-1)) {
            return Ok(());
        }
        rune_script::npcsay(cx, &["Alright", "All you have to do is hold Eak in your hands"]).await?;
        rune_script::mes(cx, &["You take Eak in your hands"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::mes(cx, &["They look a little nervous"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(cx, &["Close your eyes"]).await?;
        rune_script::mes(cx, &["You close your eyes"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(cx, &["Concentrate hard"]).await?;
        rune_script::mes(cx, &["You screw up your face in concentration"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(cx, &["And repeat after me", "Custodire"]).await?;
        option = rune_script::multi(cx, &["Custodire", "Custodian", "Custody"]).await?;
        if option == (-1) {
            return Ok(());
        } else if option != 0 {
            self.mess_up(cx).await?;
            return Ok(());
        }
        rune_script::mes(cx, &["You start to feel breeze around the room"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(cx, &["Mus"]).await?;
        option = rune_script::multi(cx, &["Mush", "Nus", "Mus"]).await?;
        if option == (-1) {
            return Ok(());
        } else if option != 2 {
            self.mess_up(cx).await?;
            return Ok(());
        }
        rune_script::mes(cx, &["You feel Eak squirm a bit in your hands"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(cx, &["Brassica!"]).await?;
        option = rune_script::multi(cx, &["Cabbage", "Brassica", "Coleslaw"]).await?;
        if option == (-1) {
            return Ok(());
        } else if option != 1 {
            self.mess_up(cx).await?;
            return Ok(());
        }
        rune_script::mes(cx, &["Eak stops squirming"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::mes(cx, &["The breeze stops"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::mes(cx, &["You feel very powerful after having cast such a complex spell"])?;
        rune_script::delay(cx, 3).await?;
        action_sender::send_sound(cx, player, Some("advance"))?;
        rune_script::mes(cx, &["@gre@You just advanced 99 EvilMagic level"])?;
        rune_script::mes(cx, &["@gre@Too bad it isn't a skill anymore"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(cx, &["You can open your eyes now"]).await?;
        rune_script::mes(cx, &["You do so"])?;
        rune_script::delay(cx, 3).await?;
        rune_script::npcsay(
            cx,
            &[
                "Eak is now protected from Death's magic",
                "You should ask them what they think you should do next",
                "If you find anything, go talk to Aggie in Draynor",
                "She's cleverer than me and could probably think of something",
                "I don't think I'll be of any more help",
            ],
        )
        .await?;
        rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::EAK_IS_IMMORTAL)?;
        Ok(())
    }
    pub async fn mess_up(&self, cx: &Cx) -> Result<()> {
        rune_script::npcsay(
            cx,
            &[
                "No no!",
                "That's not what I said",
                "We'll have to start all over",
                "Speak to me again when you can do what you're told",
            ],
        )
        .await?;
        Ok(())
    }
    pub fn is_holding_hat(&self, cx: &Cx) -> Result<bool> {
        let hat_ids: Arr<i32> = arr![ItemId::BLUE_WIZARDSHAT.id(), ItemId::BLACK_WIZARDSHAT.id(),];
        for hat_id in hat_ids.to_vec() {
            if rune_script::ifheld(cx, hat_id, 1)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub fn is_wearing_hat(&self, cx: &Cx, player: Player) -> Result<i32> {
        if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BLUE_WIZARDSHAT.id())? {
            return Ok(ItemId::BLUE_WIZARDSHAT.id());
        }
        if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BLACK_WIZARDSHAT.id())? {
            return Ok(ItemId::BLACK_WIZARDSHAT.id());
        }
        return Ok(-1);
    }
}
impl AbstractShop for BettysMagicEmporium {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![self.get_shop_world(cx, world)?,]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(self.shop.get());
    }
}
impl OpNpcTrigger for BettysMagicEmporium {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for BettysMagicEmporium {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::BETTY.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::BETTY.id() {
                rune_script::npcsay(cx, &["Welcome to the magic emporium"]).await?;
                let options: List<String> = List::new();
                options.add("Can I see your wares?".to_string());
                options.add("Sorry I'm not into magic".to_string());
                let mut quest_stage: i32 = -1;
                if nn(&config(cx)?)?.mice_to_meet_you_event(cx)?
                    && player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?
                {
                    quest_stage = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
                    if quest_stage == MiceQuestStates::EAK_CAN_TALK {
                        options.add("Your sister sent me".to_string());
                    } else if quest_stage == MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS {
                        options.add("About that spell...".to_string());
                    } else if quest_stage == MiceQuestStates::GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS {
                        options.add("Teach me to cast the spell".to_string());
                    }
                }
                let opt: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
                if opt == 0 {
                    rune_script::npcsay(cx, &["Yes"]).await?;
                    rune_script::openshop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                } else if opt == 1 {
                    rune_script::npcsay(cx, &["Send anyone my way who is"]).await?;
                }
                // No packet manip on my watch
                if nn(&config(cx)?)?.mice_to_meet_you_event(cx)? && (opt == 2) {
                    if (quest_stage == MiceQuestStates::EAK_CAN_TALK)
                        || (quest_stage == MiceQuestStates::AGREED_TO_BRING_BETTY_INGREDIENTS)
                    {
                        self.mice_to_meet_you(cx, player, npc).await?;
                    } else if quest_stage == MiceQuestStates::GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS {
                        self.mice_spell(cx, player, npc).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
