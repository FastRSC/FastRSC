package fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.plugins.triggers.*;

import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestNezikchened implements SpellNpcTrigger, EscapeNpcTrigger, KillNpcTrigger, PlayerRangeNpcTrigger, AttackNpcTrigger {

	/**
	 * @param player public method to use for third fight summons and nezichened
	 */
	private static void summonViyeldiCompanions(Script script, Player player) {
		Npc COMPANION = null;
		if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") == 1) {
			COMPANION = addnpc(NpcId.SAN_TOJALON.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(500), player);
		}
		if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") == 2) {
			COMPANION = addnpc(NpcId.IRVIG_SENAY.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(500), player);
		}
		if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") == 3) {
			COMPANION = addnpc(NpcId.RANALPH_DEVERE.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(500), player);
		}
		if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") == 4) {
			COMPANION = addnpc(NpcId.NEZIKCHENED.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(500), player);
		}
		if (COMPANION != null) {
			npcsay(script, player, COMPANION, "Corrupted are we now that Viyeldi is slain..");
			COMPANION.startCombat(player);
			npcsay(script, player, COMPANION, "Bent to this demons will and forced to bring you pain...");
		}
	}

	public static void demonFight(Script script, Player player) {
		Npc third_nezikchened = addnpc(NpcId.NEZIKCHENED.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(500), player);
		if (third_nezikchened != null) {
			delay(script);
			npcsay(script, player, third_nezikchened, "Now you try to defile my sanctuary...I will teach thee!");
			if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") <= 3) {
				npcsay(script, player, third_nezikchened, "You will pay for your disrespect by meeting some old friends...");
				mes(script, third_nezikchened, "The Demon starts chanting...");
				delay(script, 2);
				mes(script, third_nezikchened, "@yel@Nezikchened: Protectors of source, alive in death,");
				delay(script, 2);
				mes(script, third_nezikchened, "@yel@Nezikchened: do not rest while this Vacu draws breath!");
				delay(script, 2);
				if (third_nezikchened != null) {
					third_nezikchened.remove();
					mes(script, "The demon is summoning the dead hero's from the Viyeldi caves !");
					delay(script, 2);
					summonViyeldiCompanions(script, player);
				}
			} else if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") == 4) {
				mes(script, third_nezikchened, "The Demon screams in rage...");
				delay(script, 2);
				npcsay(script, player, third_nezikchened, "Raarrrrghhhh!",
					"I'll kill you myself !");
				third_nezikchened.startCombat(player);
				player.message("You feel a great sense of loss...");
				player.getSkills().setLevel(Skill.PRAYER.id(), (int) Math.ceil((double) player.getSkills().getLevel(Skill.PRAYER.id()) / 4));
				npcsay(script, player, third_nezikchened, "Your faith will help you little here.");
			} else {
				third_nezikchened.startCombat(player);
			}
		}
	}

	@Override
	public boolean blockSpellNpc(Player player, Npc n) {
		return n.getID() == NpcId.NEZIKCHENED.id() && n.getAttribute("spawnedFor", null) != null && !n.getAttribute("spawnedFor").equals(player);
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.NEZIKCHENED.id() && n.getAttribute("spawnedFor", null) != null && !n.getAttribute("spawnedFor").equals(player)) {
			player.message("Your attack passes through");
			n.remove();
		}
	}

	@Override
	public boolean blockEscapeNpc(Player player, Npc n) {
		return n.getID() == NpcId.NEZIKCHENED.id();
	}

	@Override
	public void onEscapeNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.NEZIKCHENED.id()) {
			switch (player.getQuestStage(Quests.LEGENDS_QUEST)) {
				case 3:
					npcsay(script, player, n, "Run like the coward you are, I will return stronger than before.");
					n.teleport(453, 3707);
					npcsay(script, player, n, "Next time we meet, your end will you greet!");
					n.remove();
					break;
				case 7:
					if (!player.getCache().hasKey("ran_from_2nd_nezi")) {
						player.getCache().store("ran_from_2nd_nezi", true);
					}
					n.getUpdateFlags().setChatMessage(new ChatMessage(n, "Run for your life coward...", player));
					delay(script, 3);
					n.getUpdateFlags().setChatMessage(new ChatMessage(n, "The next time you come, I will be ready for you!", player));
					delay(script, 3);
					n = changenpc(n, NpcId.ECHNED_ZEKIN.id(), true);
					if (n != null)
						delay(script, 2);
					n.remove();
					break;
				case 8:
					npcsay(script, player, n, "Ha, ha ha!",
						"Yes, see how fast the little Vacu runs...!",
						"Trouble me not, or I will crush you like the worm you are.");
					n.remove();
					break;
			}
		}
	}

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return n.getID() == NpcId.NEZIKCHENED.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.NEZIKCHENED.id()) {
			// FIRST FIGHT.
			if (player.getQuestStage(Quests.LEGENDS_QUEST) == 3 && player.getLocation().isInsideFlameWall()) {
				n.getUpdateFlags().setChatMessage(new ChatMessage(n, "Ha ha ha...I shall return for you when the time is right.", player));
				delay(script, 3);
				npcWalkFromPlayer(player, n);
				mes(script, "Your opponent is retreating");
				delay(script);
				if (n != null) {
					n.remove();
				}
				mes(script, "The demon starts an incantation...");
				delay(script, 2);
				mes(script, "@yel@Nezikchened : But I will leave you with a taste of my power...");
				delay(script, 2);
				mes(script, "As he finishes the incantation a powerful bolt of energy strikes you.");
				delay(script, 2);
				player.damage(7);
				mes(script, "@yel@Nezikchened : Haha hah ha ha ha ha....");
				delay(script, 2);
				mes(script, "The demon explodes in a powerful burst of flame that scorches you.");
				delay(script, 2);
				player.updateQuestStage(Quests.LEGENDS_QUEST, 4);
				Npc ungadulu = ifnearvisnpc(script, player, NpcId.UNGADULU.id(), 8);
				if (ungadulu != null) {
					ungadulu.initializeTalkScript(player);
				}
			}
			// SECOND FIGHT.
			else if (player.getQuestStage(Quests.LEGENDS_QUEST) == 7 && player.getLocation().isAroundBoulderRock()) {
				player.updateQuestStage(Quests.LEGENDS_QUEST, 8);
				npcsay(script, player, n, "Arrrgghhhhh, foul Vacu!");
				n.resetCombatEvent();
				mes(script, "Your opponent is retreating");
				delay(script, 3);
				npcsay(script, player, n, "You would bite the hand that feeds you!",
					"Very well, I will ready myself for our next encounter...");
				mes(script, "The Demon seems very angry now...");
				delay(script, 2);
				mes(script, "You deliver a final devastating blow to the demon, ");
				delay(script, 2);
				mes(script, "and it's unearthly frame crumbles into dust.");
				delay(script, 2);
				if (n != null) {
					n.remove();
				}
			}
			// THIRD FIGHT.
			else if (player.getQuestStage(Quests.LEGENDS_QUEST) == 8 && player.getLocation().isAroundTotemPole()) {
				player.updateQuestStage(Quests.LEGENDS_QUEST, 9);
				if (n != null) {
					n.remove();
				}
				mes(script, "You deliver the final killing blow to the foul demon.");
				delay(script, 2);
				mes(script, "The Demon crumbles into a pile of ash.");
				delay(script, 2);
				addobject(ItemId.ASHES.id(), 1, player.getX(), player.getY(), player);
				mes(script, "@yel@Nezikchened: Arrrghhhh.");
				delay(script, 2);
				mes(script, "@yel@Nezikchened: I am beaten by a mere mortal.");
				delay(script, 2);
				mes(script, "@yel@Nezikchened: I will revenge myself upon you...");
				delay(script, 2);
				say(script, player, null, "Yeah, yeah, yeah ! ",
					"Heard it all before !");
			}
			// ??
			else {
				if (n != null) {
					n.remove();
				}
			}
		}
	}

	@Override
	public boolean blockPlayerRangeNpc(Player player, Npc n) {
		return n.getID() == NpcId.NEZIKCHENED.id() && n.getAttribute("spawnedFor", null) != null && !n.getAttribute("spawnedFor").equals(player);
	}

	@Override
	public void onPlayerRangeNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.NEZIKCHENED.id() && n.getAttribute("spawnedFor", null) != null && !n.getAttribute("spawnedFor").equals(player)) {
			player.message("Your attack passes through");
			n.remove();
		}
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc affectedmob) {
		if (affectedmob.getID() == NpcId.NEZIKCHENED.id()) {
			if ((affectedmob.getAttribute("spawnedFor", null) != null && !affectedmob.getAttribute("spawnedFor").equals(player)) || !atQuestStages(player, Quests.LEGENDS_QUEST, 3, 7, 8)) {
				mes(script, "Your attack glides straight through the Demon.");
				delay(script, 2);
				mes(script, "as if it wasn't really there.");
				delay(script);
				if (affectedmob != null)
					affectedmob.remove();
			}
		}
	}

	@Override
	public boolean blockAttackNpc(Player player, Npc n) {
		if (n.getID() == NpcId.NEZIKCHENED.id()) {
			if ((n.getAttribute("spawnedFor", null) != null && !n.getAttribute("spawnedFor").equals(player)) || !atQuestStages(player, Quests.LEGENDS_QUEST, 3, 7, 8)) {
				return true;
			}
		}
		return false;
	}
}
