package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.Constants;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.AttackNpcTrigger;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.SpellNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

/**
 * This is the PK Bot plugin.
 * It has a Rune 2h, a chefs hat, monks robe,
 * 1 pray, 1 range, 1 mage, 40 attack, (the equivalent of 99 strength), and 87 hitpoints.
 * This plugin is used for healing PK Bots, and supports multiple difficulty (heal and retreats) levels.
 * Difficulty can be changed both in this file and in the Retreats npcData HashMap (through server Constants).
 */
public class PkBot implements AttackNpcTrigger, KillNpcTrigger, SpellNpcTrigger, TalkNpcTrigger {
	final int EASY_HEALS = 8, MEDIUM_HEALS = 10, HARD_HEALS = 12, EXPERT_HEALS = 14, SUPER_EXPERT_HEALS = 16;
	final int GOLD_LOW_AMOUNT = 100, GOLD_HIGH_AMOUNT = 1000, REWARD_PERCENTAGE_CHANCE = 25;
	@Override
	public boolean blockAttackNpc(Player player, Npc bot) {
		return bot.getID() == NpcId.PKBOT.id();
	}

	private void pkBotFightMethod(Player player, Npc bot) {
		if (bot.getID() == NpcId.PKBOT.id()) {
			if (!player.getLocation().inWilderness()) {
				player.message("You must be in the wilderness to attack a PK bot.");
				return;
			}
			if (Math.abs(bot.getDef().combatLevel - player.getCombatLevel()) > bot.getLocation().wildernessLevel()) {
				player.message("Your combat level difference is too great to attack that PK bot.");
				return;
			}
			//If the PK bot is currently alive, it should heal regardless of current health amount.
			if (bot.getSkills().getLevel(Skill.HITS.id()) > 0) {
				int heals = bot.getAttribute("heals", 0);
				if (heals <= MEDIUM_HEALS) {
					heals++;
					bot.setAttribute("heals", heals);
					bot.getSkills().setLevel(Skill.HITS.id(), bot.getSkills().getMaxStat(Skill.HITS.id()));
				}
			}
			player.startCombat(bot);
		}
	}

	private void pkBotOnKilledMethod(Script script, Player player, Npc bot) {
		if (bot.getID() == NpcId.PKBOT.id()) {
			bot.setAttribute("heals", 0);
			if (random(script, 1, 100) < Math.min(75, REWARD_PERCENTAGE_CHANCE)) {
				player.getWorld().registerItem(
					new GroundItem(player.getWorld(), ItemId.COINS.id(), bot.getX(), bot.getY(), random(script, GOLD_LOW_AMOUNT, GOLD_HIGH_AMOUNT), player));
				player.message("The PK bot dropped some gold.");
			} else {
				player.message("The PK bot didn't drop anything, better luck next time.");
			}
		}
	}


	@Override
	public void onAttackNpc(Script script, Player player, Npc bot) {
		pkBotFightMethod(player, bot);
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc bot) {
		pkBotOnKilledMethod(script, player, bot);
	}

	@Override
	public boolean blockKillNpc(Player player, Npc bot) {
		return bot.getID() == NpcId.PKBOT.id();
	}

	@Override
	public boolean blockSpellNpc(Player player, Npc bot) {
		return bot.getID() == NpcId.PKBOT.id();
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc bot) {
		pkBotFightMethod(player, bot);
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc bot) {
		return bot.getID() == NpcId.PKBOT.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc bot) {
		player.playerServerMessage(MessageType.QUEST, "He doesn't seem interested in talking...");
	}
}
