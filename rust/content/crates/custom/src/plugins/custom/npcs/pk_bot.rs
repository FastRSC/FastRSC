// Translated from fastrsc/content/plugins/custom/npcs/PkBot.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/*
 * This is the PK Bot plugin.
 * It has a Rune 2h, a chefs hat, monks robe,
 * 1 pray, 1 range, 1 mage, 40 attack, (the equivalent of 99 strength), and 87 hitpoints.
 * This plugin is used for healing PK Bots, and supports multiple difficulty (heal and retreats) levels.
 * Difficulty can be changed both in this file and in the Retreats npcData HashMap (through server Constants).
 */
pub struct PkBot {
    me: Weak<PkBot>,
    pub easy_heals: Field<i32>,
    pub medium_heals: Field<i32>,
    pub hard_heals: Field<i32>,
    pub expert_heals: Field<i32>,
    pub super_expert_heals: Field<i32>,
    pub gold_low_amount: Field<i32>,
    pub gold_high_amount: Field<i32>,
    pub reward_percentage_chance: Field<i32>,
}
impl PkBot {
    pub fn new(cx: &Cx) -> Result<Rc<PkBot>> {
        #[allow(unused_mut)]
        let mut this_easy_heals: i32 = 8;
        #[allow(unused_mut)]
        let mut this_medium_heals: i32 = 10;
        #[allow(unused_mut)]
        let mut this_hard_heals: i32 = 12;
        #[allow(unused_mut)]
        let mut this_expert_heals: i32 = 14;
        #[allow(unused_mut)]
        let mut this_super_expert_heals: i32 = 16;
        #[allow(unused_mut)]
        let mut this_gold_low_amount: i32 = 100;
        #[allow(unused_mut)]
        let mut this_gold_high_amount: i32 = 1000;
        #[allow(unused_mut)]
        let mut this_reward_percentage_chance: i32 = 25;
        Ok(Rc::new_cyclic(|me| PkBot {
            me: me.clone(),
            easy_heals: Field::new(this_easy_heals),
            medium_heals: Field::new(this_medium_heals),
            hard_heals: Field::new(this_hard_heals),
            expert_heals: Field::new(this_expert_heals),
            super_expert_heals: Field::new(this_super_expert_heals),
            gold_low_amount: Field::new(this_gold_low_amount),
            gold_high_amount: Field::new(this_gold_high_amount),
            reward_percentage_chance: Field::new(this_reward_percentage_chance),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PkBot> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn pk_bot_fight_method(&self, cx: &Cx, player: Player, bot: Npc) -> Result<()> {
        if bot.get_id(cx)? == NpcId::PKBOT.id() {
            if !nn(&player.get_location(cx)?)?.in_wilderness(cx)? {
                player.message(cx, Some("You must be in the wilderness to attack a PK bot."))?;
                return Ok(());
            }
            if (nn(&bot.get_def(cx)?)?.combat_level(cx)? - player.get_combat_level(cx)?).wrapping_abs()
                > nn(&bot.get_location(cx)?)?.wilderness_level(cx)?
            {
                player.message(cx, Some("Your combat level difference is too great to attack that PK bot."))?;
                return Ok(());
            }
            //If the PK bot is currently alive, it should heal regardless of current health amount.
            if bot.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? > 0 {
                let mut heals: i32 = nn(&bot.get_attribute::<i32>(cx, "heals", Some(0))?)?;
                if heals <= self.medium_heals.get() {
                    heals += 1;
                    bot.set_attribute(cx, "heals", Obj::from(heals))?;
                    bot.get_skills(cx)?.set_level(
                        cx,
                        skill::hits(cx)?.id(cx)?,
                        bot.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?,
                    )?;
                }
            }
            player.start_combat(cx, Some(bot.into()))?;
        }
        Ok(())
    }
    pub fn pk_bot_on_killed_method(&self, cx: &Cx, player: Player, bot: Npc) -> Result<()> {
        if bot.get_id(cx)? == NpcId::PKBOT.id() {
            bot.set_attribute(cx, "heals", Obj::from(0))?;
            if random(cx, 1, 100)? < 75.min(self.reward_percentage_chance.get()) {
                player.get_world(cx)?.register_item(
                    cx,
                    GroundItem::new(
                        cx,
                        player.get_world(cx)?,
                        ItemId::COINS.id(),
                        bot.get_x(cx)?,
                        bot.get_y(cx)?,
                        random(cx, self.gold_low_amount.get(), self.gold_high_amount.get())?,
                        Some(player),
                    )?,
                )?;
                player.message(cx, Some("The PK bot dropped some gold."))?;
            } else {
                player.message(cx, Some("The PK bot didn't drop anything, better luck next time."))?;
            }
        }
        Ok(())
    }
}
impl AttackNpcTrigger for PkBot {
    fn block_attack_npc(&self, cx: &Cx, player: Player, bot: Npc) -> Result<bool> {
        return Ok(bot.get_id(cx)? == NpcId::PKBOT.id());
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, bot: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.pk_bot_fight_method(cx, player, bot)?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for PkBot {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, bot: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.pk_bot_on_killed_method(cx, player, bot)?;
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, bot: Npc) -> Result<bool> {
        return Ok(bot.get_id(cx)? == NpcId::PKBOT.id());
    }
}
impl SpellNpcTrigger for PkBot {
    fn block_spell_npc(&self, cx: &Cx, player: Player, bot: Npc) -> Result<bool> {
        return Ok(bot.get_id(cx)? == NpcId::PKBOT.id());
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, bot: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.pk_bot_fight_method(cx, player, bot)?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for PkBot {
    fn block_talk_npc(&self, cx: &Cx, player: Player, bot: Npc) -> Result<bool> {
        return Ok(bot.get_id(cx)? == NpcId::PKBOT.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, bot: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.player_server_message(cx, MessageType::QUEST, Some("He doesn't seem interested in talking..."))?;
            Ok(())
        })
    }
}
