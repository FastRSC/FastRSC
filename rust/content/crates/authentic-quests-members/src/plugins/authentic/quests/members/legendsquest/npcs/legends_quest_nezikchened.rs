// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestNezikchened.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::addnpc_i32_i32_i32_i32_player;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::escape_npc_trigger::EscapeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestNezikchened {
    me: Weak<LegendsQuestNezikchened>,
}
impl LegendsQuestNezikchened {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestNezikchened>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestNezikchened { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestNezikchened> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// @param player public method to use for third fight summons and nezichened
    pub async fn summon_viyeldi_companions(cx: &Cx, player: Player) -> Result<()> {
        let mut companion: Option<Npc> = None;
        if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
            && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? == 1)
        {
            companion = addnpc_i32_i32_i32_i32_player(
                cx,
                NpcId::SAN_TOJALON.id(),
                player.get_x(cx)?,
                player.get_y(cx)?,
                TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                player,
            )?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
            && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? == 2)
        {
            companion = addnpc_i32_i32_i32_i32_player(
                cx,
                NpcId::IRVIG_SENAY.id(),
                player.get_x(cx)?,
                player.get_y(cx)?,
                TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                player,
            )?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
            && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? == 3)
        {
            companion = addnpc_i32_i32_i32_i32_player(
                cx,
                NpcId::RANALPH_DEVERE.id(),
                player.get_x(cx)?,
                player.get_y(cx)?,
                TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                player,
            )?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
            && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? == 4)
        {
            companion = addnpc_i32_i32_i32_i32_player(
                cx,
                NpcId::NEZIKCHENED.id(),
                player.get_x(cx)?,
                player.get_y(cx)?,
                TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                player,
            )?;
        }
        if companion.is_some() {
            npcsay(cx, Some(player), companion, &["Corrupted are we now that Viyeldi is slain.."]).await?;
            nn(&companion)?.start_combat(cx, Some(player.into()))?;
            npcsay(cx, Some(player), companion, &["Bent to this demons will and forced to bring you pain..."]).await?;
        }
        Ok(())
    }
    pub async fn demon_fight(cx: &Cx, player: Player) -> Result<()> {
        let third_nezikchened: Option<Npc> = addnpc_i32_i32_i32_i32_player(
            cx,
            NpcId::NEZIKCHENED.id(),
            player.get_x(cx)?,
            player.get_y(cx)?,
            TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
            player,
        )?;
        if third_nezikchened.is_some() {
            delay_none(cx).await?;
            npcsay(cx, Some(player), third_nezikchened, &["Now you try to defile my sanctuary...I will teach thee!"])
                .await?;
            if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
                && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? <= 3)
            {
                npcsay(
                    cx,
                    Some(player),
                    third_nezikchened,
                    &["You will pay for your disrespect by meeting some old friends..."],
                )
                .await?;
                mes_npc_strs(cx, third_nezikchened, &["The Demon starts chanting..."])?;
                delay(cx, 2).await?;
                mes_npc_strs(cx, third_nezikchened, &["@yel@Nezikchened: Protectors of source, alive in death,"])?;
                delay(cx, 2).await?;
                mes_npc_strs(cx, third_nezikchened, &["@yel@Nezikchened: do not rest while this Vacu draws breath!"])?;
                delay(cx, 2).await?;
                if third_nezikchened.is_some() {
                    nn(&third_nezikchened)?.remove(cx)?;
                    mes(cx, &["The demon is summoning the dead hero's from the Viyeldi caves !"])?;
                    delay(cx, 2).await?;
                    LegendsQuestNezikchened::summon_viyeldi_companions(cx, player).await?;
                }
            } else if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
                && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? == 4)
            {
                mes_npc_strs(cx, third_nezikchened, &["The Demon screams in rage..."])?;
                delay(cx, 2).await?;
                npcsay(cx, Some(player), third_nezikchened, &["Raarrrrghhhh!", "I'll kill you myself !"]).await?;
                nn(&third_nezikchened)?.start_combat(cx, Some(player.into()))?;
                player.message(cx, Some("You feel a great sense of loss..."))?;
                player.get_skills(cx)?.set_level(
                    cx,
                    skill::prayer(cx)?.id(cx)?,
                    ((player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? as f64) / 4.0).ceil() as i32,
                )?;
                npcsay(cx, Some(player), third_nezikchened, &["Your faith will help you little here."]).await?;
            } else {
                nn(&third_nezikchened)?.start_combat(cx, Some(player.into()))?;
            }
        }
        Ok(())
    }
}
impl AttackNpcTrigger for LegendsQuestNezikchened {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::NEZIKCHENED.id() {
                if (affectedmob.get_attribute::<Obj>(cx, "spawnedFor", None)?.is_some()
                    && (!nn(&affectedmob.get_attribute_str::<Obj>(cx, "spawnedFor")?)?
                        .equals(cx, Obj::from(player))?))
                    || (!at_quest_stages(
                        cx,
                        player,
                        fastrsc_content_api::api::constants::quests::LEGENDS_QUEST,
                        &[3, 7, 8],
                    )?)
                {
                    mes(cx, &["Your attack glides straight through the Demon."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["as if it wasn't really there."])?;
                    delay_none(cx).await?;
                    if true {
                        affectedmob.remove(cx)?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if n.get_id(cx)? == NpcId::NEZIKCHENED.id() {
            if (n.get_attribute::<Obj>(cx, "spawnedFor", None)?.is_some()
                && (!nn(&n.get_attribute_str::<Obj>(cx, "spawnedFor")?)?.equals(cx, Obj::from(player))?))
                || (!at_quest_stages(
                    cx,
                    player,
                    fastrsc_content_api::api::constants::quests::LEGENDS_QUEST,
                    &[3, 7, 8],
                )?)
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl EscapeNpcTrigger for LegendsQuestNezikchened {
    fn block_escape_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::NEZIKCHENED.id());
    }
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, player: Player, mut n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::NEZIKCHENED.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    3 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Run like the coward you are, I will return stronger than before."],
                        )
                        .await?;
                        n.teleport(cx, 453, 3707)?;
                        npcsay(cx, Some(player), Some(n), &["Next time we meet, your end will you greet!"]).await?;
                        n.remove(cx)?;
                    }
                    7 => {
                        if !player.get_cache(cx)?.has_key(cx, Some("ran_from_2nd_nezi"))? {
                            player.get_cache(cx)?.store(cx, Some("ran_from_2nd_nezi"), true)?;
                        }
                        n.get_update_flags(cx)?.set_chat_message(
                            cx,
                            Some(ChatMessage::new(
                                cx,
                                Some(n.into()),
                                "Run for your life coward...",
                                Some(player.into()),
                            )?),
                        )?;
                        delay(cx, 3).await?;
                        n.get_update_flags(cx)?.set_chat_message(
                            cx,
                            Some(ChatMessage::new(
                                cx,
                                Some(n.into()),
                                "The next time you come, I will be ready for you!",
                                Some(player.into()),
                            )?),
                        )?;
                        delay(cx, 3).await?;
                        n = nn(&changenpc(cx, Some(n), NpcId::ECHNED_ZEKIN.id(), true)?)?;
                        if true {
                            delay(cx, 2).await?;
                        }
                        n.remove(cx)?;
                    }
                    8 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ha, ha ha!",
                                "Yes, see how fast the little Vacu runs...!",
                                "Trouble me not, or I will crush you like the worm you are.",
                            ],
                        )
                        .await?;
                        n.remove(cx)?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for LegendsQuestNezikchened {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::NEZIKCHENED.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::NEZIKCHENED.id() {
                // FIRST FIGHT.
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 3)
                    && nn(&player.get_location(cx)?)?.is_inside_flame_wall(cx)?
                {
                    n.get_update_flags(cx)?.set_chat_message(
                        cx,
                        Some(ChatMessage::new(
                            cx,
                            Some(n.into()),
                            "Ha ha ha...I shall return for you when the time is right.",
                            Some(player.into()),
                        )?),
                    )?;
                    delay(cx, 3).await?;
                    npc_walk_from_player(cx, player, Some(n))?;
                    mes(cx, &["Your opponent is retreating"])?;
                    delay_none(cx).await?;
                    if true {
                        n.remove(cx)?;
                    }
                    mes(cx, &["The demon starts an incantation..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["@yel@Nezikchened : But I will leave you with a taste of my power..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["As he finishes the incantation a powerful bolt of energy strikes you."])?;
                    delay(cx, 2).await?;
                    player.damage(cx, 7)?;
                    mes(cx, &["@yel@Nezikchened : Haha hah ha ha ha ha...."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["The demon explodes in a powerful burst of flame that scorches you."])?;
                    delay(cx, 2).await?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 4)?;
                    let ungadulu: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::UNGADULU.id(), 8)?;
                    if ungadulu.is_some() {
                        nn(&ungadulu)?.initialize_talk_script(cx, player)?;
                    }
                } else {
                    // SECOND FIGHT.
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 7)
                        && nn(&player.get_location(cx)?)?.is_around_boulder_rock(cx)?
                    {
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 8)?;
                        npcsay(cx, Some(player), Some(n), &["Arrrgghhhhh, foul Vacu!"]).await?;
                        n.reset_combat_event(cx)?;
                        mes(cx, &["Your opponent is retreating"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You would bite the hand that feeds you!",
                                "Very well, I will ready myself for our next encounter...",
                            ],
                        )
                        .await?;
                        mes(cx, &["The Demon seems very angry now..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["You deliver a final devastating blow to the demon, "])?;
                        delay(cx, 2).await?;
                        mes(cx, &["and it's unearthly frame crumbles into dust."])?;
                        delay(cx, 2).await?;
                        if true {
                            n.remove(cx)?;
                        }
                    } else {
                        // THIRD FIGHT.
                        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                            == 8)
                            && nn(&player.get_location(cx)?)?.is_around_totem_pole(cx)?
                        {
                            player.update_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::LEGENDS_QUEST,
                                9,
                            )?;
                            if true {
                                n.remove(cx)?;
                            }
                            mes(cx, &["You deliver the final killing blow to the foul demon."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["The Demon crumbles into a pile of ash."])?;
                            delay(cx, 2).await?;
                            addobject(cx, ItemId::ASHES.id(), 1, player.get_x(cx)?, player.get_y(cx)?, player)?;
                            mes(cx, &["@yel@Nezikchened: Arrrghhhh."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["@yel@Nezikchened: I am beaten by a mere mortal."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["@yel@Nezikchened: I will revenge myself upon you..."])?;
                            delay(cx, 2).await?;
                            say(cx, Some(player), None, &["Yeah, yeah, yeah ! ", "Heard it all before !"]).await?;
                        } else {
                            // ??
                            if true {
                                n.remove(cx)?;
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for LegendsQuestNezikchened {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::NEZIKCHENED.id())
            && n.get_attribute::<Obj>(cx, "spawnedFor", None)?.is_some())
            && (!nn(&n.get_attribute_str::<Obj>(cx, "spawnedFor")?)?.equals(cx, Obj::from(player))?));
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::NEZIKCHENED.id()) && n.get_attribute::<Obj>(cx, "spawnedFor", None)?.is_some())
                && (!nn(&n.get_attribute_str::<Obj>(cx, "spawnedFor")?)?.equals(cx, Obj::from(player))?)
            {
                player.message(cx, Some("Your attack passes through"))?;
                n.remove(cx)?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for LegendsQuestNezikchened {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::NEZIKCHENED.id())
            && n.get_attribute::<Obj>(cx, "spawnedFor", None)?.is_some())
            && (!nn(&n.get_attribute_str::<Obj>(cx, "spawnedFor")?)?.equals(cx, Obj::from(player))?));
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::NEZIKCHENED.id()) && n.get_attribute::<Obj>(cx, "spawnedFor", None)?.is_some())
                && (!nn(&n.get_attribute_str::<Obj>(cx, "spawnedFor")?)?.equals(cx, Obj::from(player))?)
            {
                player.message(cx, Some("Your attack passes through"))?;
                n.remove(cx)?;
            }
            Ok(())
        })
    }
}
