package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.content.minigame.combatodyssey.Tier;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.custom.minigames.CombatOdyssey;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GoblinDiplomacy implements QuestInterface, TalkNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.GOBLIN_DIPLOMACY;
	}

	@Override
	public String getQuestName() {
		return "Goblin diplomacy";
	}

	@Override
	public int getQuestPoints() {
		return Quest.GOBLIN_DIPLOMACY.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		if (player.getConfig().INFLUENCE_INSTEAD_QP) {
			player.message("Well done you have completed the goblin quest");
		} else {
			player.message("Well done you have completed the goblin diplomacy quest");
		}
		final QuestReward reward = Quest.GOBLIN_DIPLOMACY.reward();
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		player.message("general wartface gives you a gold bar as thanks");
		var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.GOLD_BAR.id(), 1));
	}

	public void onTalkNpc(Script script, Player player, final Npc n) {
		final Npc otherGoblin = n.getID() == NpcId.GENERAL_WARTFACE.id() ? player.getWorld().getNpc(NpcId.GENERAL_BENTNOZE.id(),
			314, 330, 441, 457) : player.getWorld().getNpc(NpcId.GENERAL_WARTFACE.id(), 321, 445,
			326, 449);
		if (n.getID() == NpcId.GENERAL_WARTFACE.id() || n.getID() == NpcId.GENERAL_BENTNOZE.id()) {
			// a deliberate deviation (design §2, U221): Wartface leads whichever general is clicked, as the recordings
			// show; upstream lets the clicked general lead (GoblinDiplomacy.java:61-165, :205-211).
			final Npc wartface = n.getID() == NpcId.GENERAL_WARTFACE.id() ? n : otherGoblin;
			final Npc bentnoze = n.getID() == NpcId.GENERAL_WARTFACE.id() ? otherGoblin : n;
			if (player.getQuestStage(this) == 0) {
				npcsay(script, player, wartface, "green armour best");
				npcsay(script, player, bentnoze, "No no Red every time");
				npcsay(script, player, wartface, "go away human, we busy");
			} else if (player.getQuestStage(this) == 1) {
				npcsay(script, player, wartface, "green armour best");
				npcsay(script, player, bentnoze, "No no Red every time");
				npcsay(script, player, wartface, "go away human, we busy");

				int option = multi(script, player, n, false, //do not send over
					"Why are you arguing about the colour of your armour?",
					"Wouldn't you prefer peace?",
					"Do you want me to pick an armour colour for you?");
				switch (option) {
					case 0: // yes
						say(script, player, n, "Why are you arguing about the colour of your armour?");
						npcsay(script, player, wartface, "We decide to celebrate goblin new century",
							"By changing the colour of our armour",
							"Light blue get boring after a bit",
							"And we want change",
							"Problem is they want different change to us");
						break;
					case 1: // No
						say(script, player, n, "Wouldn't you prefer peace");
						npcsay(script, player, wartface,
							"Yeah peace is good as long as it is peace wearing Green armour");
						npcsay(script, player, bentnoze, "But green to much like skin!",
							"Nearly make you look naked!");
						break;
					case 2:
						say(script, player, n, "Do you want me to pick an armour colour for you?",
							"different to either green or red");
						npcsay(script, player, wartface, "Hmm me dunno what that'd look like",
							"You'd have to bring me some, so us could decide");
						npcsay(script, player, bentnoze, "Yep bring us orange armour");
						npcsay(script, player, wartface, "Yep orange might be good");
						player.updateQuestStage(getQuestId(), 2);
				}
			} else if (player.getQuestStage(this) == 2) {
				npcsay(script, player, wartface, "Oh it you");
				if (player.getCarriedItems().hasCatalogID(ItemId.ORANGE_GOBLIN_ARMOUR.id())) {
					say(script, player, n, "I have some orange armour");
					mes(script, "You give some goblin armour to the goblins");
					delay(script, 3);
					// The armour may be gone by the end of the wait, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.ORANGE_GOBLIN_ARMOUR.id())) == -1) return;
					npcsay(script, player, wartface, "No I don't like that much");
					npcsay(script, player, bentnoze, "It clashes with my skin colour");
					npcsay(script, player, wartface, "Try bringing us dark blue armour");
					player.updateQuestStage(getQuestId(), 3);
				} else {
					npcsay(script, player, wartface, "Have you got some orange goblin armour yet?");
					say(script, player, n, "Err no");
					npcsay(script, player, wartface, "Come back when you have some");
				}
			} else if (player.getQuestStage(this) == 3) {
				npcsay(script, player, wartface, "Oh it you");
				if (player.getCarriedItems().hasCatalogID(ItemId.BLUE_GOBLIN_ARMOUR.id())) {
					say(script, player, n, "I have some dark blue armour");
					mes(script, "You give some goblin armour to the goblins");
					delay(script, 3);
					// The armour may be gone by the end of the wait, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.BLUE_GOBLIN_ARMOUR.id())) == -1) return;
					npcsay(script, player, wartface, "Doesn't seem quite right");
					npcsay(script, player, bentnoze, "maybe if it was a bit lighter");
					npcsay(script, player, wartface, "Yeah try light blue");
					say(script, player, n,
						"I thought that was the amour you were changing from",
						"But never mind, anything is worth a try");
					player.updateQuestStage(getQuestId(), 4);
				} else {
					npcsay(script, player, wartface, "Have you got some Dark Blue goblin armour yet?");
					say(script, player, n, "Err no");
					npcsay(script, player, wartface, "Come back when you have some");
				}
			} else if (player.getQuestStage(this) == 4) {
				if (player.getCarriedItems().hasCatalogID(ItemId.GOBLIN_ARMOUR.id())) {
					say(script, player, n, "Ok I've got light blue armour");
					mes(script, "You give some goblin armour to the goblins");
					delay(script, 3);
					// The armour may be gone by the end of the talk, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.GOBLIN_ARMOUR.id())) == -1) return;
					npcsay(script, player, wartface, "That is rather nice");
					npcsay(script, player, bentnoze,
						"Yes I could see myself wearing somethin' like that");
					npcsay(script, player, wartface, "It' a deal then", "Light blue it is",
						"Thank you for sorting our argument");

					player.sendQuestComplete(script, Quests.GOBLIN_DIPLOMACY);
				} else {
					npcsay(script, player, wartface, "Have you got some Light Blue goblin armour yet?");
					say(script, player, n, "Err no");
					npcsay(script, player, wartface, "Come back when you have some");
				}
			} else if (player.getQuestStage(this) == -1) { // COMPLETED
				if (config(script).WANT_COMBAT_ODYSSEY) {
					if (CombatOdyssey.getIntroStage(player) == CombatOdyssey.MET_BIGGUM) {
						if (CombatOdyssey.biggumMissing(script)) return;
						int newTier = 0;
						CombatOdyssey.biggumSay(script, player, "Generals of lowland village!",
							"Big dumb human is on big long killing spree for Radimus",
							"What kills to do?");
						npcsay(script, player, n, "Ha! Dis gon be gud");
						npcsay(script, player, otherGoblin, "Shut up warty and give tasks");
						npcsay(script, player, n, "You shut up and give tasks!");
						npcsay(script, player, otherGoblin, "Flodrot pay attention cause humans not too bright");
						CombatOdyssey.biggumSay(script, player, "Yes yes, give things to kill");
						npcsay(script, player, n, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
						npcsay(script, player, otherGoblin, "Human can ask Flodrot what to kill first");
						npcsay(script, player, n, "Come back to us when done with these");
						CombatOdyssey.assignNewTier(script, player, newTier);
						return;
					} else if (CombatOdyssey.getCurrentTier(player) == 0) {
						if (CombatOdyssey.isTierCompleted(player)) {
							if (CombatOdyssey.biggumMissing(script)) return;
							int newTier = 1;
							// We do this first since the rewards are associated with the next tier.
							CombatOdyssey.assignNewTier(script, player, newTier);
							npcsay(script, player, otherGoblin, "Well done human");
							npcsay(script, player, n, "Here is little help for final task we give");
							CombatOdyssey.giveRewards(script, player, n);
							npcsay(script, player, otherGoblin, "Last thing to kill is");
							Tier tier = player.getWorld().getCombatOdyssey().getTier(newTier);
							npcsay(script, player, otherGoblin, tier.getTasksAndCounts());
							npcsay(script, player, n, "Go talk with Thormac the sorcerer when done");
						} else {
							npcsay(script, player, n, "Talk to Flodrot, he know what to kill");
						}
						return;
					}
				}
				if (config(script).WANT_COMBAT_ODYSSEY && CombatOdyssey.getCurrentTier(player) > 0
					|| (CombatOdyssey.getIntroStage(player) == CombatOdyssey.NOT_STARTED
					&& CombatOdyssey.getPrestige(player) > 0)) {
					npcsay(script, player, wartface,
						"Now you've solved our argument and killed thousands we gotta think of something else to do");
				} else {
					npcsay(script, player, wartface,
						"Now you've solved our argument we gotta think of something else to do");
				}
				npcsay(script, player, bentnoze, "Yep, we bored now");
			}
		} else if (n.getID() == NpcId.GOBLIN_RED_ARMOUR_LVL13.id()) {
			npcsay(script, player, n, "Red Armour best");
			int gobopt = multi(script, player, n, "Err Ok", "Why is red best?");
			if (gobopt == 1) {
				npcsay(script, player, n, "Cos General Bentnoze says so",
					"And he bigger than me");
			}
		} else if (n.getID() == NpcId.GOBLIN_GREEN_ARMOUR_LVL13.id()) {
			npcsay(script, player, n, "green Armour best");
			int gobopt = multi(script, player, n, "Err Ok", "Why is green best?");
			if (gobopt == 1) {
				npcsay(script, player, n, "I forgot now",
					"but General Wartface says it is",
					"So it must be");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GENERAL_WARTFACE.id() || n.getID() == NpcId.GENERAL_BENTNOZE.id()
			|| n.getID() == NpcId.GOBLIN_RED_ARMOUR_LVL13.id()
			|| n.getID() == NpcId.GOBLIN_GREEN_ARMOUR_LVL13.id();
	}
}
