// Translated from fastrsc/content/plugins/authentic/quests/members/Observatory.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::constants::skill::Skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_common::plugins::shared::model::xp_reward::XPReward;

pub struct Observatory {
    me: Weak<Observatory>,
    pub selected_number: Field<i32>,
}
impl Observatory {
    pub fn new(cx: &Cx) -> Result<Rc<Observatory>> {
        #[allow(unused_mut)]
        let mut this_selected_number: i32 = 0;
        Ok(Rc::new_cyclic(|me| Observatory { me: me.clone(), selected_number: Field::new(this_selected_number) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Observatory> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn give_optional_reward(&self, cx: &Cx, player: Player, n: Option<Npc>, skill: Skill) -> Result<()> {
        let orig_xp_reward: Rc<XPReward> = Arr::from_vec(stream::filter(
            nn(&nn(&cx.statics::<QuestStatics>()?.observatory_quest.get().reward(cx)?)?.get_xp_rewards(cx)?)?.to_vec(),
            |x| -> Result<_> {
                Ok(!nn(&x.get_skill(cx)?)?
                    .equals(cx, Obj::from(fastrsc_content_api::api::constants::skills::CRAFTING.to_string()))?)
            },
        )?)
        .get(0)?;
        let xp_reward: Rc<XPReward> = orig_xp_reward.copy_to(cx, skill)?;
        inc_stat(
            cx,
            player,
            nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
            xp_reward.get_base_xp(cx)?,
            xp_reward.get_var_xp(cx)?,
        )?;
        Ok(())
    }
    pub async fn constellation_name_and_reward(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        if self.selected_number.get() == 0 {
            npcsay(
                cx,
                Some(player),
                n,
                &["Virgo the virtuous", "The strong and peaceful nature of virgo boosts your defence"],
            )
            .await?;
            self.give_optional_reward(cx, player, n, skill::defense(cx)?)?;
        } else if self.selected_number.get() == 1 {
            npcsay(cx, Some(player), n, &["Libra the scales", "The scales of justice award you with Law Runes"])
                .await?;
            give(cx, Some(player), ItemId::LAW_RUNE.id(), 3)?;
        } else if self.selected_number.get() == 2 {
            npcsay(
                cx,
                Some(player),
                n,
                &["Gemini the twins", "The double nature of Gemini awards you a two-handed weapon"],
            )
            .await?;
            give(cx, Some(player), ItemId::BLACK_2_HANDED_SWORD.id(), 1)?;
        } else if self.selected_number.get() == 3 {
            npcsay(cx, Some(player), n, &["Pisces the fish", "The gods rain food from the sea on you"]).await?;
            give(cx, Some(player), ItemId::TUNA.id(), 3)?;
        } else if self.selected_number.get() == 4 {
            npcsay(cx, Some(player), n, &["Taurus the bull", "You are given the strength of a bull"]).await?;
            give(cx, Some(player), ItemId::FULL_SUPER_STRENGTH_POTION.id(), 1)?;
        } else if self.selected_number.get() == 5 {
            npcsay(cx, Some(player), n, &["Aquarius the water-bearer", "the Gods of water award you with water runes"])
                .await?;
            give(cx, Some(player), ItemId::WATER_RUNE.id(), 25)?;
        } else if self.selected_number.get() == 6 {
            npcsay(cx, Some(player), n, &["Scorpio the scorpion", "The scorpion gives you poison from it's sting"])
                .await?;
            give(cx, Some(player), ItemId::WEAPON_POISON.id(), 1)?;
        } else if self.selected_number.get() == 7 {
            npcsay(cx, Some(player), n, &["Aries the ram", "The ram's strength improves your attack abilites"]).await?;
            self.give_optional_reward(cx, player, n, skill::attack(cx)?)?;
        } else if self.selected_number.get() == 8 {
            npcsay(cx, Some(player), n, &["Sagittarius the Centaur", "The Gods award you a maple longbow"]).await?;
            give(cx, Some(player), ItemId::MAPLE_LONGBOW.id(), 1)?;
        } else if self.selected_number.get() == 9 {
            npcsay(cx, Some(player), n, &["Leo the lion", "The power of the lion has increased your hitpoints"])
                .await?;
            self.give_optional_reward(cx, player, n, skill::hits(cx)?)?;
        } else if self.selected_number.get() == 10 {
            npcsay(cx, Some(player), n, &["Capricorn the goat", "you are granted an increase in strength"]).await?;
            self.give_optional_reward(cx, player, n, skill::strength(cx)?)?;
        } else if self.selected_number.get() == 11 {
            npcsay(cx, Some(player), n, &["Cancer the crab", "The armoured crab gives you an amulet of protection"])
                .await?;
            give(cx, Some(player), ItemId::EMERALD_AMULET_OF_PROTECTION.id(), 1)?;
        }
        // all constellations give uncut sapphire
        give(cx, Some(player), ItemId::UNCUT_SAPPHIRE.id(), 1)?;
        Ok(())
    }
    pub fn constellation(&self, cx: &Cx, player: Player, stage: i32) -> Result<()> {
        self.selected_number.set(0);
        // quest completed, always show scorpion
        if stage == (-1) {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                                 *                                                                                                                               *                                                                                                      *                                                                                                                     *                    *                                                                                                                                                                                                                                                     *                                                                                         *                                                                                                                                                                                                                                *              *                                                                                                    *                    *                                                                                                   *        *                                                                           ",
                true,
            )?;
            return Ok(());
        } else {
            // show no image on telescope at this stage
            if stage < 6 {
                action_sender::send_box(
                    cx,
                    Some(player),
                    "                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      ",
                    true,
                )?;
                return Ok(());
            }
        }
        let random: i32 = data_conversions::random(cx, 0, 11)?;
        if random == 0 {
            //
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                    *                                                                                               *                                                                                                                             *                                   *                                                                                                               *                  *                                                                     *         *                                                                                                                                                 *     *                                                                                  *                          *                                                                                                                    *                                                                                                    *                                                                                                                                 *                                                          ",
                true,
            )?;
        } else if random == 1 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                                *                                                                                            *                                                                                                                           *             *                                                                                                                                                                                                                                                                    *                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               *                                                                                                                                                                                                                             *                                                    ",
                true,
            )?;
        } else if random == 2 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                 *                                                                                                                                 *                                                                                                        *                                                                                                                                                                                                                                                 *                        *                                                                                                                               *                                                                                                                                                                                                                        *                                                                                                                              *                                                                                                                  *                                                                                                                                      *                                     ",
                true,
            )?;
        } else if random == 3 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                              *                                                                                                                    *                                                                                                                                                                                                                                                 *                                                                                                                                                                                                                                            *                                                                                                                                                                                                                                           *                                                                                                                                                                                                                                           *          *                   *                                                                                                                                       *             *                                                                                                                   *                                                                                                                                   *                                                                                             *        *                          ",
                true,
            )?;
        } else if random == 4 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                       *                                                                                                                                                                                                                                               *                                                                                                                                                                                                                                                                          *                                                                                                                    *                                                                                                                              *                                                                                                                                          *                                                                                                               *           *                                                                                                                                                                                                                                   *                                                                                                                                                                                                                                         *                                    ",
                true,
            )?;
        } else if random == 5 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                      *                                                                                                                      *                                                                                                                                          *                                                                                                *                                    *                                                                                              *                                                                                                                                                                                                                       *                                                                                                                *                                                                                                                            *                                                                      ",
                true,
            )?;
        } else if random == 6 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                                 *                                                                                                                               *                                                                                                      *                                                                                                                     *                    *                                                                                                                                                                                                                                                     *                                                                                         *                                                                                                                                                                                                                                *              *                                                                                                    *                    *                                                                                                   *        *                                                                           ",
                true,
            )?;
        } else if random == 7 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             *                                                                                                                                     *                                                                                                                             *                                                                                            *                                                                                                                *                                                                                                                                                       *                            ",
                true,
            )?;
        } else if random == 8 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                        *  *                                                                                                                                         *                                                                                                                   *                                                                                                             *                                                                                                                                                                                                                                                               *                                                                                                      *                                                                                                                                                *                                                                                                                                                                                                                                        *                                                                                 *                                                              ",
                true,
            )?;
        } else if random == 9 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                                   *                                                                                                             *                                                                                                        *                              *                                                                                                              *                                                                                          *                                                                                                                                        *             *                                                                                                                                                                                                                               *                                                                                                                                           *                                                                                                                               *                                 ",
                true,
            )?;
        } else if random == 10 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                                               *                                                                                                                   *                                                                                         *                                                                                                                  *                *                                                                                                                                                                                                                                                                  *                                                                                                 *                                                                                                                                                                                                                                                     *       *                                               ",
                true,
            )?;
        } else if random == 11 {
            action_sender::send_box(
                cx,
                Some(player),
                "                                                                                                                                                                                                                                                                                                           *                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   *                                                                                                                                                                                                                                               *                                                                                                                                                                                                                                                                                                                                                                   *                                                                                                                                                                                                                                                                 *                                 ",
                true,
            )?;
        }
        self.selected_number.set(random);
        Ok(())
    }
}
impl QuestInterface for Observatory {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::OBSERVATORY_QUEST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Observatory quest (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.observatory_quest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.observatory_quest.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in stream::filter(nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec(), |x| -> Result<_> {
                Ok(!nn(&x.get_skill(cx)?)?
                    .equals(cx, Obj::from(fastrsc_content_api::api::constants::skills::NONE.to_string()))?)
            })? {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            player.get_cache(cx)?.remove(cx, Some("keep_key_gate"))?;
            Ok(())
        })
    }
}
impl OpLocTrigger for Observatory {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![928, 937, 936, 929, 917, 930, 919, 935, 934, 927, 925,]),
            obj.get_id(cx)?,
        )? || (((obj.get_id(cx)? == 926) && (obj.get_x(cx)? == 689)) && (obj.get_y(cx)? == 3513)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 928 {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 0 {
                    player.teleport_i32_i32_bool(cx, 712, 3512, false)?;
                    player.message(cx, Some("You climb down the ladder"))?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 6)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    player.teleport_i32_i32_bool(cx, 712, 3512, false)?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 1)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? <= 5)
                {
                    let assistant: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::OBSERVATORY_ASSISTANT.id(), 6)?;
                    if assistant.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            assistant,
                            &["Take great care down there", "Remember the goblins have taken over the cavern"],
                        )
                        .await?;
                        say(cx, Some(player), assistant, &["Oh, okay thanks for the warning"]).await?;
                        player.teleport_i32_i32_bool(cx, 712, 3512, false)?;
                    }
                    return Ok(());
                }
            } else if obj.get_id(cx)? == 937 {
                player.message(cx, Some("You open the chest"))?;
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        936,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 936 {
                player.message(cx, Some("You search the chest"))?;
                player.message(cx, Some("The chest contains nothing"))?;
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        937,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 929 {
                player.message(cx, Some("You open the chest"))?;
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        917,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 917 {
                player.message(cx, Some("You search the chest"))?;
                player.message(cx, Some("The chest contains a poisonous spider!"))?;
                let spider: Option<Npc> = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::DUNGEON_SPIDER.id(),
                    obj.get_x(cx)?,
                    obj.get_y(cx)?,
                    120000,
                )?;
                nn(&spider)?.set_chasing(cx, Some(player))?;
                player.get_world(cx)?.register_game_object(
                    cx,
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        929,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 930 {
                player.message(cx, Some("You open the chest"))?;
                player.get_world(cx)?.register_game_object(
                    cx,
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        919,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 919 {
                // KEY CHEST FOUND!
                player.message(cx, Some("You search the chest"))?;
                player.message(cx, Some("You find a small key inside"))?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KEEP_KEY.id(), Some(false))? {
                    mes(cx, &["You already have a keep key"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Another one will have no use"])?;
                    delay(cx, 3).await?;
                } else {
                    give(cx, Some(player), ItemId::KEEP_KEY.id(), 1)?;
                }
                player.get_world(cx)?.register_game_object(
                    cx,
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        930,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 935 {
                player.message(cx, Some("You open the chest"))?;
                player.get_world(cx)?.register_game_object(
                    cx,
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        934,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == 934 {
                // POISON CURE FOUND!
                player.message(cx, Some("You search the chest"))?;
                player.message(cx, Some("The chest contains some poison cure"))?;
                give(cx, Some(player), ItemId::ONE_CURE_POISON_POTION.id(), 1)?;
                player.get_world(cx)?.register_game_object(
                    cx,
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        935,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if ((obj.get_id(cx)? == 926) && (obj.get_x(cx)? == 689)) && (obj.get_y(cx)? == 3513) {
                // 690
                // 3514
                if player.get_cache(cx)?.has_key(cx, Some("keep_key_gate"))?
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    if player.get_y(cx)? <= 3513 {
                        player.teleport_i32_i32_bool(cx, 690, 3514, false)?;
                        say(cx, Some(player), None, &["I'd better be quick", "There may be more guards about"]).await?;
                    } else {
                        player.message(cx, Some("you go through the gate"))?;
                        player.teleport_i32_i32_bool(cx, 690, 3513, false)?;
                    }
                } else {
                    player.message(cx, Some("The gate is locked"))?;
                }
            } else if obj.get_id(cx)? == 927 {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LENS_MOULD.id(), Some(false))? {
                    player.message(cx, Some("Underneath you find a peculiar mould"))?;
                    give(cx, Some(player), ItemId::LENS_MOULD.id(), 1)?;
                } else {
                    player.message(cx, Some("You already have this lens mould"))?;
                    player.message(cx, Some("Another one will be of no use"))?;
                }
            } else if obj.get_id(cx)? == 925 {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1) {
                    let professor: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::PROFESSOR.id(), 10)?;
                    if professor.is_some() {
                        player.message(cx, Some("You look through the telescope"))?;
                        self.constellation(cx, player, player.get_quest_stage(cx, self.get_quest_id(cx)?)?)?;
                        let completed_quest: i32 = multi(
                            cx,
                            player,
                            professor,
                            &[
                                "I can see a constellation through the telescope",
                                "I see something, but I don't know what it is",
                            ],
                        )
                        .await?;
                        if completed_quest == 0 {
                            npcsay(cx, Some(player), professor, &["Yes, I feel the stars have a message for you..."])
                                .await?;
                        } else if completed_quest == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &["With time you may come to learn", "The secrets of the stars"],
                            )
                            .await?;
                        }
                    }
                    return Ok(());
                } else if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 6 {
                    let professor: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::PROFESSOR.id(), 10)?;
                    if professor.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            professor,
                            &["Well done, well done!!", "Let's see what the stars have in store for us today"],
                        )
                        .await?;
                        player.message(cx, Some("You look through the telescope"))?;
                        self.constellation(cx, player, player.get_quest_stage(cx, self.get_quest_id(cx)?)?)?;
                        let telescop: i32 =
                            multi(cx, player, professor, &["I can see a constellation", "What am I looking at ?"])
                                .await?;
                        if telescop == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &[
                                    "Yes, with this device",
                                    "The heavens are opened to us...",
                                    "The constellation you saw was",
                                ],
                            )
                            .await?;
                            self.constellation_name_and_reward(cx, player, professor).await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::OBSERVATORY_QUEST)
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &["By Saradomin's earlobes!", "You must be a friend of the gods indeed"],
                            )
                            .await?;
                            player.message(cx, Some("Well done, you have completed the Observatory quest"))?;
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &["Look in your backpack for your reward", "In payment for your work"],
                            )
                            .await?;
                            player.message(
                                cx,
                                Some(
                                    "After repairing the telescope you feel more knowledgable in the skill of crafting",
                                ),
                            )?;
                            npcsay(cx, Some(player), professor, &["Now I have work to do..."]).await?;
                            player.message(cx, Some("The professor goes about his business"))?;
                        } else if telescop == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &["This is the revealed sky", "The constellation you saw was"],
                            )
                            .await?;
                            self.constellation_name_and_reward(cx, player, professor).await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::OBSERVATORY_QUEST)
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &["By Saradomin's earlobes!", "You must be a friend of the gods indeed"],
                            )
                            .await?;
                            player.message(cx, Some("Well done, you have completed the Observatory quest"))?;
                            npcsay(
                                cx,
                                Some(player),
                                professor,
                                &["Look in your backpack for your reward", "In payment for your work"],
                            )
                            .await?;
                            player.message(
                                cx,
                                Some(
                                    "After repairing the telescope you feel more knowledgable in the skill of crafting",
                                ),
                            )?;
                            npcsay(cx, Some(player), professor, &["Now I have work to do..."]).await?;
                            player.message(cx, Some("The professor goes about his business"))?;
                        }
                    }
                } else {
                    player.message(cx, Some("It seems that the telescope is not operational"))?;
                    self.constellation(cx, player, player.get_quest_stage(cx, self.get_quest_id(cx)?)?)?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Observatory {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((((n.get_id(cx)? == NpcId::OBSERVATORY_ASSISTANT.id())
            || (n.get_id(cx)? == NpcId::OBSERVATORY_PROFESSOR.id()))
            || (n.get_id(cx)? == NpcId::PROFESSOR.id()))
            || (n.get_id(cx)? == NpcId::GOBLIN_GUARD.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::PROFESSOR.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello friend",
                                "This is my poorly telescope",
                                "It's been tampered with and is not working",
                                "If your good at crafting",
                                "I would appreciate your help!",
                                "Come to the reception if you can",
                            ],
                        )
                        .await?;
                    }
                    1 | 2 | 3 | 4 | 5 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello friend",
                                "I hope you get all the parts soon",
                                "Return to the reception",
                                "When you have the things I need",
                            ],
                        )
                        .await?;
                    }
                    6 => {
                        npcsay(cx, Some(player), Some(n), &["Hello friend", "It's time to use the telescope"]).await?;
                    }
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello friend", "The stars hold many secrets", "The moon rises in Scorpio..."],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::OBSERVATORY_ASSISTANT.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["Hello wanderer", "Do you require any assistance ?"])
                            .await?;
                        let first: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Yes, what do you two do here ?",
                                "No, just looking around thanks",
                                "Can I have a look through that telescope ?",
                            ],
                        )
                        .await?;
                        if first == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "This is the observatory reception",
                                    "Up on the cliff is the observatory dome",
                                    "From here we view the heavens",
                                    "That is before the telescope was damaged",
                                    "By those monsters outside...",
                                ],
                            )
                            .await?;
                        } else if first == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Okay, be my guest", "If you need any help let me know..."],
                            )
                            .await?;
                        } else if first == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I'm sorry but it's broken!", "The Professor will explain if you speak to him"],
                            )
                            .await?;
                        }
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["How can I help you ?"]).await?;
                        let help: i32 =
                            multi(cx, player, Some(n), &["I can't find any planks!", "I dont need any help thanks"])
                                .await?;
                        if help == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I understand planks can be found at the barbarian outpost",
                                    "To the north east of ardougne",
                                    "You will probably have to trek over there to find some...",
                                ],
                            )
                            .await?;
                        } else if help == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh, okay then if you are sure"]).await?;
                            player.message(cx, Some("The assistant continues with his work"))?;
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["How can I help you ?"]).await?;
                        let bronze: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["I can't see any bronze around", "I dont need any help thanks"],
                        )
                        .await?;
                        if bronze == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You'll need to mix purified copper and tin together", "To produce this metal"],
                            )
                            .await?;
                        } else if bronze == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh, okay then if you are sure"]).await?;
                            player.message(cx, Some("The assistant continues with his work"))?;
                        }
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(n), &["How can I help you ?"]).await?;
                        let molten: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["I'm having problems getting glass", "I don't need any help thanks"],
                        )
                        .await?;
                        if molten == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Don't you know how to make glass ?",
                                    "Unfortunately we dont have those skills",
                                    "I remember reading about that somewhere...",
                                ],
                            )
                            .await?;
                        } else if molten == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh, okay then if you are sure"]).await?;
                            player.message(cx, Some("The assistant continues with his work"))?;
                        }
                    }
                    4 => {
                        npcsay(cx, Some(player), Some(n), &[" How can I help you ?"]).await?;
                        let mould: i32 =
                            multi(cx, player, Some(n), &["I cant find the lens mould", "I don't need any help thanks"])
                                .await?;
                        if mould == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Can't you find the mould ?",
                                    "I'm sure I heard one of those goblins talking about it...",
                                    "I bet they have hidden it somewhere",
                                ],
                            )
                            .await?;
                        } else if mould == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh, okay then if you are sure"]).await?;
                            player.message(cx, Some("The assistant continues with his work"))?;
                        }
                    }
                    5 => {
                        npcsay(cx, Some(player), Some(n), &["How can I help you ?"]).await?;
                        let lens: i32 =
                            multi(cx, player, Some(n), &["I can't make the lens!", "I don't need any help thanks"])
                                .await?;
                        if lens == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Crafting objects like this requires skill",
                                    "You may need to practice more first...",
                                ],
                            )
                            .await?;
                        } else if lens == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh, okay then if you are sure"]).await?;
                            player.message(cx, Some("The assistant continues with his work"))?;
                        }
                    }
                    6 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well hello again",
                                "thanks for helping out the professor",
                                "You've made my life much easier!",
                                "Have a drink on me!",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The assistant gives you some wine"))?;
                        say(cx, Some(player), Some(n), &["Thanks very much"]).await?;
                        give(cx, Some(player), ItemId::WINE.id(), 1)?;
                    }
                    -1 => {
                        if !player.get_cache(cx)?.has_key(cx, Some("observatory_assistant_drink"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well hello again",
                                    "thanks for helping out the professor",
                                    "You've made my life much easier!",
                                    "Have a drink on me!",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The assistant gives you some wine"))?;
                            give(cx, Some(player), ItemId::WINE.id(), 1)?;
                            say(cx, Some(player), Some(n), &["Thanks very much"]).await?;
                            player.get_cache(cx)?.store(cx, Some("observatory_assistant_drink"), true)?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(n), &["Thanks again"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::OBSERVATORY_PROFESSOR.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["Hello adventurer", "What brings you to these parts ?"])
                            .await?;
                        let first: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "I am lost!!!",
                                "I'd like to have a look through that telescope",
                                "Whats the ladder over there for ?",
                                "It is of no concern of yours...",
                            ],
                        )
                        .await?;
                        //do not send over
                        if first == 0 {
                            say(cx, Some(player), Some(n), &["I am lost!!!"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Lost ? it must have been those gnomes that have lead you astray",
                                    "Head North-East to find the land Ardougne",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I'm sure I'll find the way", "Thanks for your help"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["No problem at all, come and visit again"]).await?;
                        } else if first == 1 {
                            say(cx, Some(player), Some(n), &["I'd like to have a look through that telescope"]).await?;
                            npcsay(cx, Some(player), Some(n), &["So would I !!", "The trouble is, its not working"])
                                .await?;
                            say(cx, Some(player), Some(n), &["What do you mean ?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Did you see those houses outside ?"]).await?;
                            say(cx, Some(player), Some(n), &["Yes, I've seen them"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well it's a family of goblins",
                                    "Since they moved here they cause me nothing but trouble",
                                    "Last week my telescope was tampered with",
                                    "And now parts need replacing before it can be used again",
                                    "Err, I don't suppose you would be willing to help?",
                                ],
                            )
                            .await?;
                            let second: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Sounds interesting, what can I do for you ?",
                                    "Oh sorry, I don't have time for that",
                                ],
                            )
                            .await?;
                            if second == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Oh thanks so much!",
                                        "I need three new parts for the telescope so it can be used again",
                                        "I need wood to make a new tripod",
                                        "Bronze to make a new tube",
                                        "And glass for a replacement lens",
                                        "My assistant will help you obtaining these",
                                        "Ask him if you need any help",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["Okay what do I need to do ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["First I need three planks of wood for the tripod"],
                                )
                                .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if second == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Oh dear, I really do need some help",
                                        "If you see anyone who can help please send them my way",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("The Professor carries on with his duties"))?;
                            }
                        } else if first == 2 {
                            say(cx, Some(player), Some(n), &["What's the ladder there for ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "The ladder leads to the entrance of the cavern",
                                    "That leads from here to the observatory",
                                ],
                            )
                            .await?;
                        } else if first == 3 {
                            say(cx, Some(player), Some(n), &["It is of no concern of yours..."]).await?;
                            npcsay(cx, Some(player), Some(n), &["Okay Okay, there's no need to be insulting!"]).await?;
                            player.message(cx, Some("The professor carries on with his studies"))?;
                        }
                    }
                    1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I'ts my helping hand back again!", "Do you have the planks yet ?"],
                        )
                        .await?;
                        let planks: i32 =
                            multi(cx, player, Some(n), &["Yes I've got them", "No, sorry not yet"]).await?;
                        if planks == 0 {
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::PLANK.id())?
                                >= 3
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Well done, I can start the tripod construction now", "Now for the bronze"],
                                )
                                .await?;
                                // The planks may be gone by the end of the line, and are taken whole or not at all, a deliberate deviation (design §2, U182).
                                if !ifheld(cx, player, ItemId::PLANK.id(), 3)? {
                                    return Ok(());
                                }
                                for i in 0..3 {
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::PLANK.id())?))?;
                                }
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["You don't seem to have enough planks!", "I need three in total"],
                                )
                                .await?;
                            }
                        } else if planks == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh dear, well please bring them soon"]).await?;
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &[" Hello again, do you have the bronze yet ?"]).await?;
                        let bronze: i32 = multi(cx, player, Some(n), &["Yes I have it", "I'm still looking"]).await?;
                        if bronze == 0 {
                            if player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .count_id_i32(cx, ItemId::BRONZE_BAR.id())?
                                >= 1
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Great, now all I need is the lens made", "Next on the list is molten glass"],
                                )
                                .await?;
                                // The bronze bar may be gone by the end of the line, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::BRONZE_BAR.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                            } else {
                                npcsay(cx, Some(player), Some(n), &["That's not bronze!", "Please bring me some"])
                                    .await?;
                            }
                        } else if bronze == 1 {
                            npcsay(cx, Some(player), Some(n), &["Please carry on trying to find some"]).await?;
                        }
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(n), &["How are you getting on finding me some glass ?"]).await?;
                        let molten: i32 =
                            multi(cx, player, Some(n), &["Here it is!", "No luck yet I'm afraid"]).await?;
                        if molten == 0 {
                            if player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .count_id_i32(cx, ItemId::MOLTEN_GLASS.id())?
                                >= 1
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Excellent! now all I need is to make the lens",
                                        "Oh no, I can't use this glass!",
                                        "Until I find the lens mould used to cast it",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["What do you mean, lens mould"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I need my lens mould",
                                        "Without it I'll never get the correct shape",
                                        "I'll have to ask you to try and find it",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Sorry, you don't have any glass with you",
                                        "Please don't tease me, I really need this part!",
                                    ],
                                )
                                .await?;
                            }
                        } else if molten == 1 {
                            npcsay(cx, Some(player), Some(n), &["I hope you find some soon"]).await?;
                        }
                    }
                    4 => {
                        npcsay(cx, Some(player), Some(n), &["Did you bring me the mould ?"]).await?;
                        let mould: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Yes, I've managed to find it", "I haven't found it yet", "I had it then lost it"],
                        )
                        .await?;
                        if mould == 0 {
                            if player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .count_id_i32(cx, ItemId::LENS_MOULD.id())?
                                >= 1
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "At last you've brought all the items I need",
                                        "To repair the telescope",
                                        "Oh no! I can't do this",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["What do you mean ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "My crafting skill is not good enough",
                                        "To finish this off",
                                        "Are you skilled at crafting ?",
                                    ],
                                )
                                .await?;
                                let craft: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Yes I have much experience in crafting", "No sorry I'm not good at that"],
                                )
                                .await?;
                                if craft == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Thank goodness for that!",
                                            "You can use the mould with molten glass",
                                            "To make a new lens",
                                            "As long as you have practised your crafting skills",
                                        ],
                                    )
                                    .await?;
                                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
                                } else if craft == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Oh dear, without the lens its useless",
                                            "Maybe you'll find someone who can Finish the job for you ?",
                                        ],
                                    )
                                    .await?;
                                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
                                }
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Where is the mould! You dont even have it on you", "Please try and find it"],
                                )
                                .await?;
                            }
                        } else if mould == 1 {
                            npcsay(cx, Some(player), Some(n), &["Perhaps the goblins have stolen it ?"]).await?;
                        } else if mould == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, I wouldn't worry",
                                    "No doubt the goblins copied the design",
                                    "I'm sure if you checked again",
                                    "You'll find another one",
                                ],
                            )
                            .await?;
                        }
                    }
                    5 => {
                        npcsay(cx, Some(player), Some(n), &["Is the lens finished ?"]).await?;
                        let finished: i32 =
                            multi(cx, player, Some(n), &["Yes here it is", "I haven't finished it yet"]).await?;
                        if finished == 0 {
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::LENS.id())?
                                >= 1
                            {
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::LENS.id())?))?;
                                npcsay(cx, Some(player), Some(n), &["Wonderful, at last I can fix the telescope"])
                                    .await?;
                                if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::LENS_MOULD.id(),
                                    Some(false),
                                )? {
                                    npcsay(cx, Some(player), Some(n), &["I'll take back that mould for use again"])
                                        .await?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::LENS_MOULD.id())?))?;
                                }
                                npcsay(cx, Some(player), Some(n), &["Meet me at the Observatory later..."]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 6)?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Why do you tell lies ?", "Please come back when the lens is made"],
                                )
                                .await?;
                            }
                        } else if finished == 1 {
                            npcsay(cx, Some(player), Some(n), &["Oh, okay please hurry"]).await?;
                        }
                    }
                    6 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["The telescope is now repaired", "Let's go to the Observatory"],
                        )
                        .await?;
                    }
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Aha, my friend returns",
                                "Thanks for all your help with the telescope",
                                "What can I do for you ?",
                            ],
                        )
                        .await?;
                        let completed_quest: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Do you have any more quests", "Nothing, thanks"],
                        )
                        .await?;
                        //do not send over
                        if completed_quest == 0 {
                            say(cx, Some(player), Some(n), &["Do you have any more quests ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["No I'm all out of quests now", "But the stars may hold a secret for you..."],
                            )
                            .await?;
                        } else if completed_quest == 1 {
                            say(cx, Some(player), Some(n), &["Nothing, thanks"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Okay no problem"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GOBLIN_GUARD.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["What are you doing here ?", "This is our domain now", "Begone foul human!"],
                )
                .await?;
                n.start_combat(cx, Some(player.into()))?;
            }
            Ok(())
        })
    } // DUNGEON SPIDER 656 poison
}
impl UseLocTrigger for Observatory {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 926) && (item.get_catalog_id(cx)? == ItemId::KEEP_KEY.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 926) && (item.get_catalog_id(cx)? == ItemId::KEEP_KEY.id()) {
                player.message(cx, Some("The gate unlocks"))?;
                player.message(cx, Some("The keep key is broken - I'll discard it"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KEEP_KEY.id())?))?;
                if !player.get_cache(cx)?.has_key(cx, Some("keep_key_gate"))? {
                    player.get_cache(cx)?.store(cx, Some("keep_key_gate"), true)?;
                }
                let guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GOBLIN_GUARD.id(), 5)?;
                if guard.is_some() {
                    nn(&guard)?.set_chasing(cx, Some(player))?;
                }
            }
            Ok(())
        })
    }
}
