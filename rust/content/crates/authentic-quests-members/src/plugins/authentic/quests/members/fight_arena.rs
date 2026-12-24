// Translated from fastrsc/content/plugins/authentic/quests/members/FightArena.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct FightArena {
    me: Weak<FightArena>,
}
impl FightArena {
    pub const GUARDS_CUPBOARD_OPEN: i32 = 382;
    pub const GUARDS_CUPBOARD_CLOSED: i32 = 381;
    pub fn new(cx: &Cx) -> Result<Rc<FightArena>> {
        Ok(Rc::new_cyclic(|me| FightArena { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FightArena> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for FightArena {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::FIGHT_ARENA);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Fight Arena (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.fight_arena.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            mes(cx, &["you have completed the fight arena quest"])?;
            delay(cx, 3).await?;
            mes(cx, &["Lady Servil gives you 1000 gold coins"])?;
            delay(cx, 3).await?;
            mes(cx, &["you gain two quest points"])?;
            delay(cx, 3).await?;
            give(cx, Some(player), ItemId::COINS.id(), 1000)?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.fight_arena.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            player.get_cache(cx)?.remove(cx, Some("freed_servil"))?;
            player.get_cache(cx)?.remove(cx, Some("killed_ogre"))?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for FightArena {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::KHAZARD_SCORPION.id(),
                NpcId::KHAZARD_OGRE.id(),
                NpcId::BOUNCER.id(),
                NpcId::GENERAL_KHAZARD.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KHAZARD_OGRE.id() {
                if !player.get_cache(cx)?.has_key(cx, Some("killed_ogre"))? {
                    player.get_cache(cx)?.store(cx, Some("killed_ogre"), true)?;
                }
                player.message(cx, Some("You kill the ogre"))?;
                mes(cx, &["Jeremy's father survives"])?;
                delay(cx, 3).await?;
                let justin: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::JUSTIN_SERVIL.id(), 15)?;
                if justin.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        justin,
                        &["You saved my life and my son's", "I am eternally in your debt brave traveller"],
                    )
                    .await?;
                }
                addnpc(cx, player.get_world(cx)?, NpcId::GENERAL_KHAZARD.id(), 613, 708, 30000)?;
                delay(cx, 2).await?;
                let general: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GENERAL_KHAZARD.id(), 8)?;
                if general.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        general,
                        &[
                            "Haha, well done, well done that was rather entertaining",
                            "I'm the great General Khazard",
                            "And the two men you just saved are my property",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), general, &["They belong to no one"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        general,
                        &["I suppose we could find some arrangement", "for their freedom... hmmmm"],
                    )
                    .await?;
                    say(cx, Some(player), general, &["What do you mean?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        general,
                        &[
                            "I'll let them go but you must stay and fight for me",
                            "You'll make me double the gold if you manage to last a few fights",
                            "Guards! take him away!",
                        ],
                    )
                    .await?;
                    player.message(cx, Some("Khazard's men have locked you in a cell"))?;
                    player.teleport_i32_i32_bool(cx, 609, 715, false)?;
                    nn(&general)?.remove(cx)?;
                }
            } else if n.get_id(cx)? == NpcId::KHAZARD_SCORPION.id() {
                player.message(cx, Some("You defeat the scorpion"))?;
                addnpc(cx, player.get_world(cx)?, NpcId::GENERAL_KHAZARD.id(), 613, 708, 30000)?;
                delay(cx, 2).await?;
                let general_again: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GENERAL_KHAZARD.id(), 15)?;
                if general_again.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        general_again,
                        &[
                            "Not bad, not bad at all",
                            "I think you need a tougher challenge",
                            "Time for my puppy",
                            "Guards, guards bring on bouncer",
                        ],
                    )
                    .await?;
                    nn(&general_again)?.remove(cx)?;
                }
                mes(cx, &["From above you hear a voice..."])?;
                delay(cx, 3).await?;
                mes(cx, &["Ladies and gentlemen!"])?;
                delay(cx, 3).await?;
                mes(cx, &["Todays second round"])?;
                delay(cx, 3).await?;
                addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::BOUNCER.id(),
                    612,
                    708,
                    TimeUnit::SECONDS.to_millis(cx, 1000)? as i32,
                )?;
                player.message(cx, Some("between the Outsider and bouncer"))?;
                let bouncer: Option<Npc> = player.get_world(cx)?.get_npc_by_id(cx, NpcId::BOUNCER.id())?;
                if bouncer.is_some() {
                    nn(&bouncer)?.set_chasing(cx, Some(player))?;
                }
            } else if n.get_id(cx)? == NpcId::BOUNCER.id() {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? != 2 {
                    return Ok(());
                }
                player.message(cx, Some("You defeat bouncer"))?;
                addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::GENERAL_KHAZARD.id(),
                    613,
                    708,
                    TimeUnit::SECONDS.to_millis(cx, 1000)? as i32,
                )?;
                delay(cx, 2).await?;
                let general_again: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GENERAL_KHAZARD.id(), 15)?;
                if general_again.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        general_again,
                        &["nooooo! bouncer, how dare you?", "you've taken the life of my only friend!"],
                    )
                    .await?;
                    player.message(cx, Some("Khazard looks very angry"))?;
                    npcsay(
                        cx,
                        Some(player),
                        general_again,
                        &["now you'll suffer traveller, prepare to meet your maker"],
                    )
                    .await?;
                    mes(cx, &["No, he doesn't look happy at all"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You might want to run for it"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Go back to lady servil to claim your reward"])?;
                    delay(cx, 3).await?;
                    nn(&general_again)?.set_chasing(cx, Some(player))?;
                }
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
            } else if n.get_id(cx)? == NpcId::GENERAL_KHAZARD.id() {
                player.message(cx, Some("You kill general khazard"))?;
                player.message(cx, Some("but he shall return"))?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for FightArena {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((obj.get_id(cx)? == FightArena::GUARDS_CUPBOARD_OPEN)
            || (obj.get_id(cx)? == FightArena::GUARDS_CUPBOARD_CLOSED))
            && ((obj.get_y(cx)? == 683) || (obj.get_y(cx)? == 1623)))
            || ((obj.get_id(cx)? == 371) && ((obj.get_y(cx)? == 700) || (obj.get_y(cx)? == 707))))
            || ((obj.get_id(cx)? == 371) && (obj.get_y(cx)? == 716)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == FightArena::GUARDS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == FightArena::GUARDS_CUPBOARD_CLOSED))
                && ((obj.get_y(cx)? == 683) || (obj.get_y(cx)? == 1623))
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, FightArena::GUARDS_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, FightArena::GUARDS_CUPBOARD_CLOSED)?;
                } else {
                    if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KHAZARD_CHAINMAIL.id(), None)?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KHAZARD_HELMET.id(), None)?))
                        && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 1)
                    {
                        player.message(cx, Some("You search the cupboard..."))?;
                        player.message(cx, Some("You find a khazard helmet"))?;
                        player.message(cx, Some("You find a khazard chainmail"))?;
                        give(cx, Some(player), ItemId::KHAZARD_CHAINMAIL.id(), 1)?;
                        give(cx, Some(player), ItemId::KHAZARD_HELMET.id(), 1)?;
                    } else {
                        player.message(cx, Some("You search the cupboard, but find nothing"))?;
                    }
                }
            } else if (obj.get_id(cx)? == 371) && ((obj.get_y(cx)? == 700) || (obj.get_y(cx)? == 707)) {
                let joe: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::FIGHTSLAVE_JOE.id(), 5)?;
                if joe.is_some() {
                    say(cx, Some(player), joe, &["are you ok?"]).await?;
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            joe,
                            &["spare me your fake pity", "I spit on Khazard's grave and all who do his bidding"],
                        )
                        .await?;
                    } else {
                        npcsay(cx, Some(player), joe, &["you're not safe here traveller", "leave while you still can"])
                            .await?;
                    }
                }
                let kelvin: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::FIGHTSLAVE_KELVIN.id(), 5)?;
                if kelvin.is_some() {
                    say(cx, Some(player), kelvin, &["hello there"]).await?;
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            kelvin,
                            &["get away, get away", "one day i'll have my revenge", "and i'll have all your heads!"],
                        )
                        .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            kelvin,
                            &["you're a brave man", "if the guards get you", "you'll be in here next"],
                        )
                        .await?;
                    }
                }
            } else if (obj.get_id(cx)? == 371) && (obj.get_y(cx)? == 716) {
                if (player.get_cache(cx)?.has_key(cx, Some("freed_servil"))?
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 3))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    player.message(cx, Some("You have already freed jeremy"))?;
                    return Ok(());
                }
                let servil: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::JEREMY_SERVIL.id(), 5)?;
                if servil.is_some() {
                    if player.get_cache(cx)?.has_key(cx, Some("guard_sleeping"))?
                        && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::KHAZARD_CELL_KEYS.id(),
                            Some(false),
                        )?
                    {
                        say(cx, Some(player), servil, &["Jeremy, look, I have the cell keys"]).await?;
                        npcsay(cx, Some(player), servil, &["Wow! Please help me"]).await?;
                        say(cx, Some(player), servil, &["ok, keep quiet"]).await?;
                        npcsay(cx, Some(player), servil, &["Set me free then we can find dad"]).await?;
                        mes(cx, &["You use your key to open the cell door"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The gate swings open"])?;
                        delay(cx, 3).await?;
                        player.play_sound(cx, "opendoor")?;
                        player.get_world(cx)?.replace_game_object(
                            cx,
                            Some(obj),
                            Some(GameObject::new(
                                cx,
                                obj.get_world(cx)?,
                                obj.get_location(cx)?,
                                181,
                                obj.get_direction(cx)?,
                                obj.get_type(cx)?,
                            )?),
                        )?;
                        player.get_world(cx)?.delayed_spawn_object(
                            cx,
                            obj.get_loc(cx)?,
                            nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
                        )?;
                        nn(&servil)?.teleport(cx, 605, 718)?;
                        say(cx, Some(player), servil, &["There you go, now we need to find your father"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            servil,
                            &["I overheard a guard talking", "I think they've taken him to the arena"],
                        )
                        .await?;
                        say(cx, Some(player), servil, &["OK we'd better hurry"]).await?;
                        npcsay(cx, Some(player), servil, &[" I'll run ahead"]).await?;
                        nn(&servil)?.remove(cx)?;
                        player.get_cache(cx)?.store(cx, Some("freed_servil"), true)?;
                        player.get_cache(cx)?.remove(cx, Some("guard_sleeping"))?;
                        let guard: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::GUARD_KHAZARD_BYPRISONER.id(), 5)?;
                        if guard.is_some() {
                            npcsay(cx, Some(player), guard, &["What are you doing?", "It's an imposter!"]).await?;
                            delay(cx, 2).await?;
                            nn(&guard)?.set_chasing(cx, Some(player))?;
                        }
                        return Ok(());
                    }
                    npcsay(cx, Some(player), servil, &["I'm Jeremy Servil", "Please sir, don't hurt me"]).await?;
                    say(cx, Some(player), servil, &["I'm here to help", "Where do they keep the keys?"]).await?;
                    npcsay(cx, Some(player), servil, &["The guard keeps them.. always"]).await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for FightArena {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::LADY_SERVIL.id(),
                NpcId::LOCAL.id(),
                NpcId::GUARD_KHAZARD_BRIBABLE.id(),
                NpcId::GUARD_KHAZARD_BYPRISONER.id(),
                NpcId::GUARD_KHAZARD_MACE.id(),
                NpcId::JEREMY_SERVIL.id(),
                NpcId::HENGRAD.id(),
                NpcId::GENERAL_KHAZARD.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::HENGRAD.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2)
                    && player.get_cache(cx)?.has_key(cx, Some("killed_ogre"))?
                {
                    say(cx, Some(player), Some(n), &["Are you ok stranger?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I'm fine thanks, my name's Hengrad", "So khazard got his hands on you too?"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I'm afraid so"]).await?;
                    npcsay(cx, Some(player), Some(n), &["If you're lucky you may last as long as me"]).await?;
                    say(cx, Some(player), Some(n), &["How long have you been here?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I've been in khazard's prisons ever since i can remember",
                            "I was a child when his men kidnapped me",
                            "My whole life has been spent killing and fighting",
                            "All in the hope that one day I'll escape",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Don't give up"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Thanks friend..wait..sshh,the guard is coming", "He'll be taking one of us to the arena"],
                    )
                    .await?;
                    mes(cx, &["A guard approaches the cell"])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(n), &["Looks like it's you,good luck friend"]).await?;
                    mes(cx, &["The guard leads you to the arena"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["For your battle"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 609, 705, false)?;
                    mes(cx, &["From above you hear a voice..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Ladies and gentlemen!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Todays first fight between the outsider"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["And everyone's favorite scorpion has begun"])?;
                    delay(cx, 3).await?;
                    addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::KHAZARD_SCORPION.id(),
                        609,
                        707,
                        TimeUnit::SECONDS.to_millis(cx, 1000)? as i32,
                    )?;
                    let scorp: Option<Npc> = player.get_world(cx)?.get_npc_by_id(cx, NpcId::KHAZARD_SCORPION.id())?;
                    if scorp.is_some() {
                        nn(&scorp)?.set_chasing(cx, Some(player))?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::JEREMY_SERVIL.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 3)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    player.message(cx, Some("You need to kill the creatures in the arena"))?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2)
                    && player.get_cache(cx)?.has_key(cx, Some("freed_servil"))?
                {
                    say(cx, Some(player), Some(n), &["Jeremy where's your father?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Quick, help him! that beast will kill him", "He can't fight! he's too old!"],
                    )
                    .await?;
                    mes(cx, &["You see Jeremy's father Justin"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Trying to escape an ogre"])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(n), &["Please help him!"]).await?;
                    addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::KHAZARD_OGRE.id(),
                        611,
                        706,
                        TimeUnit::SECONDS.to_millis(cx, 1000)? as i32,
                    )?;
                    let ogre: Option<Npc> = player.get_world(cx)?.get_npc_by_id(cx, NpcId::KHAZARD_OGRE.id())?;
                    if ogre.is_some() {
                        nn(&ogre)?.set_chasing(cx, Some(player))?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::GUARD_KHAZARD.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 3)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["You're the outsider who killed bouncer!", "on-guard fiend!"])
                        .await?;
                    n.set_chasing(cx, Some(player))?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                    && player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["damn thieves, that was good armour", "did you see anyone around here?"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["me? no, no one"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hmmmmm"]).await?;
                } else {
                    say(cx, Some(player), Some(n), &["Hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Who goes there?"]).await?;
                    say(cx, Some(player), Some(n), &["..er .. i'm.."]).await?;
                    npcsay(cx, Some(player), Some(n), &["I don't know you", "Get out of my house strange"]).await?;
                    player.message(cx, Some("He doesn't seem too friendly"))?;
                }
            } else if n.get_id(cx)? == NpcId::GUARD_KHAZARD_MACE.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 3)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["you're the outsider who killed bouncer", "die traitor!"])
                        .await?;
                    n.set_chasing(cx, Some(player))?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["hello"]).await?;
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                    && player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "can i help you stranger?",
                            "oh.. you're a guard as well",
                            "that's ok then",
                            "we don't like outsiders around here",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["i don't know you stranger", "get of our land"]).await?;
                    n.set_chasing(cx, Some(player))?;
                }
            } else if n.get_id(cx)? == NpcId::GUARD_KHAZARD_BYPRISONER.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 2)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                    {
                        if nn(&data_conversions::get_random(cx)?)?.next_boolean(cx)? {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i hope you're keeping busy?"]).await?;
                            say(cx, Some(player), Some(n), &["of course"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello, hope you're keeping busy?"]).await?;
                            say(cx, Some(player), Some(n), &["of course"]).await?;
                        }
                        if player.get_quest_stage(cx, self.get_quest_id(cx)?)? != 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "General Khazard doesn't tolerate the lazy",
                                    "if you're not keeping busy",
                                    "i'll practice my combat skills on your hide",
                                ],
                            )
                            .await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["this area is restricted, leave now", "OUT and don't come back!"],
                        )
                        .await?;
                        mes(cx, &["the guard has thrown you out"])?;
                        delay(cx, 3).await?;
                        player.teleport_i32_i32_bool(cx, 602, 717, false)?;
                    }
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["long live General Khazard"]).await?;
                npcsay(cx, Some(player), Some(n), &["erm.. yes.. soldier", "i take it you're new"]).await?;
                say(cx, Some(player), Some(n), &["you could say that"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Khazard died two hundred years ago",
                        "however his dark spirit remains",
                        "in the form of the undead maniac...General Khazard",
                        "remember he is your master, always watching",
                        "you got that, newbie?",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["undead, maniac, master, got it - loud and clear"]).await?;
            } else if n.get_id(cx)? == NpcId::GUARD_KHAZARD_BRIBABLE.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 3)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                    {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["less chat and more work", "i can't stand lazy guards"])
                            .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["this area is restricted, leave now", "OUT and don't come back!"],
                        )
                        .await?;
                        mes(cx, &["the guard has thrown you out"])?;
                        delay(cx, 3).await?;
                        player.teleport_i32_i32_bool(cx, 621, 698, false)?;
                    }
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("guard_sleeping"))?
                    || player.get_cache(cx)?.has_key(cx, Some("freed_servil"))?
                {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KHAZARD_CELL_KEYS.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["please, let me rest"]).await?;
                    } else {
                        say(cx, Some(player), Some(n), &["i've lost the keys"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["what?! you're foolish..", "hiccup.. and i'm drunk", "here, i've got another set"],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::KHAZARD_CELL_KEYS.id(), 1)?;
                    }
                    return Ok(());
                }
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2 {
                    say(cx, Some(player), Some(n), &["hello again"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "bored, bored, bored",
                            "you would think the slaves would be more entertaining",
                            "selfish.. the lot of 'em",
                        ],
                    )
                    .await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KHALI_BREW.id(), Some(false))? {
                        say(cx, Some(player), Some(n), &["do you still fancy a drink?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I really shouldn't... ok then, just the one", "this stuff looks good"],
                        )
                        .await?;
                        // The brew may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KHALI_BREW.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        mes(cx, &["the guard takes a mouthful of drink"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["blimey this stuff is pretty good", "it's not too strong is it?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["no, not at all, you'll be fine"]).await?;
                        mes(cx, &["the guard finishes the bottle"])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(n), &["that is some gooood stuff", "yeah... woooh... yeah"])
                            .await?;
                        mes(cx, &["the guard seems quite typsy"])?;
                        delay(cx, 3).await?;
                        say(cx, Some(player), Some(n), &["are you alright?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["yeesshh, ooohh, 'hiccup'", "maybe i should relax for a while...."],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["good idea, i'll look after the prisoners"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok then, here, 'hiccup',", "take these keys", "any trouble you give 'em a good beating"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["no problem, i'll keep them in line"]).await?;
                        npcsay(cx, Some(player), Some(n), &["zzzzz zzzzz zzzzz"]).await?;
                        mes(cx, &["the guard is asleep"])?;
                        delay(cx, 3).await?;
                        player.get_cache(cx)?.store(cx, Some("guard_sleeping"), true)?;
                        give(cx, Some(player), ItemId::KHAZARD_CELL_KEYS.id(), 1)?;
                    }
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["long live General Khazard"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "erm.. yes.. quite right",
                        "have you come to laugh at the fight slaves?",
                        "i used to really enjoy it",
                        "but after a while they become quite boring",
                        "now i just want a decent drink",
                        "mind you, too much khali brew and i'll fall asleep",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::LOCAL.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 3)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                    {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["please, i haven't done anything"]).await?;
                        say(cx, Some(player), Some(n), &["what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i love General Khazard, please believe me"]).await?;
                    } else {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello stranger", "Khazard's got some great fights lined up this week", "i can't wait"],
                        )
                        .await?;
                    }
                    return Ok(());
                }
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2 {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "are you enjoying the arena?",
                            "i heard the servil family are fighting soon",
                            "should be very entertaining",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1 {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hello stranger are you new to these parts?"]).await?;
                    say(cx, Some(player), Some(n), &["i suppose i am"]).await?;
                    npcsay(cx, Some(player), Some(n), &["what's your business?"]).await?;
                    say(cx, Some(player), Some(n), &["just visiting friends in the cells"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "visiting, that's funny",
                            "only khazard guards are allowed to see prisoners",
                            "so unless you know where to get some khazard armour",
                            "you won't be visiting anyone",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "hello stranger are you new to these parts?",
                        "you look lost",
                        "i suppose you're here for the fight arena?",
                        "there are some rich folk fighting tomorrow",
                        "should be entertaining",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::LADY_SERVIL.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hi there, looks like you're in some trouble"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh, i wish this broken cart was my only problem"]).await?;
                        npcsay(cx, Some(player), Some(n), &["sob.. i've got to find my family.. sob"]).await?;
                        let first: i32 =
                            multi(cx, player, Some(n), &["I hope you can, good luck", "can i help you?"]).await?;
                        if first == 0 {
                            npcsay(cx, Some(player), Some(n), &[" sob..sob"]).await?;
                        } else if first == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "sob.. would you? please?",
                                    "i'm Lady Servil, my husband's Sir Servil",
                                    "we were travelling north with my son",
                                    "when we were ambushed by general Khazard's men",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["general Khazard? i haven't heard of him"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "he's been after me ever since i",
                                    "declined his hand in marriage",
                                    "now he's kidnapped my husband and son",
                                    "to fight slaves in his",
                                    "battle arena, to the south of here",
                                    "i hate to think what he'll do to them",
                                    "he's a sick, twisted man",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I'll try my best to return your family"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "please do, i'm a wealthy woman",
                                    "and can reward you handsomely",
                                    "i'll be waiting for you here",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                        }
                    }
                    1 | 2 => {
                        if !player.get_cache(cx)?.has_key(cx, Some("freed_servil"))? {
                            say(cx, Some(player), Some(n), &["hello Lady Servil"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Brave traveller, please..bring back my family"])
                                .await?;
                        } else {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Lady Servil, i've freed your son",
                                    "but he has returned to the arena to try and help your husband",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["oh no, they won't stand a chance", "please go back and help"],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["Lady Servil"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you're alive, i thought Khazard's men took you",
                                "My son and husband are safe and recovering at home",
                                "without you they would certainly be dead",
                                "I am truly grateful for your service",
                                "all i can offer in return is material wealth",
                                "please take these coins and enjoy",
                            ],
                        )
                        .await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::FIGHT_ARENA)
                            .await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["Hello lady Servil"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["oh hello my dear", "my husband and son are resting", "while i wait for the cart fixer"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["hope he's not too long"]).await?;
                        npcsay(cx, Some(player), Some(n), &["thanks again for everything"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GENERAL_KHAZARD.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        // unsure if at stage 2 would have had different
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["who dares enter my home?", "you, a feeble traveller"])
                            .await?;
                        say(cx, Some(player), Some(n), &["..feeble!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'll enjoy spilling your blood", "face your doom!"])
                            .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    3 | -1 => {
                        say(cx, Some(player), Some(n), &["i thought i was rid of you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you might not believe it young one",
                                "but you can't kill what's already dead",
                                "die, foul smelling creature",
                            ],
                        )
                        .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for FightArena {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 371) && (obj.get_y(cx)? == 716))
            && (item.get_catalog_id(cx)? == ItemId::KHAZARD_CELL_KEYS.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == 371) && (obj.get_y(cx)? == 716))
                && (item.get_catalog_id(cx)? == ItemId::KHAZARD_CELL_KEYS.id())
            {
                player.message(cx, Some("To unlock the gate, left click on it"))?;
            }
            Ok(())
        })
    }
}
