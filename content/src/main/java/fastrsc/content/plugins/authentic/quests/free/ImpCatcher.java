package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ImpCatcher implements QuestInterface, TalkNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.IMP_CATCHER;
	}

	@Override
	public String getQuestName() {
		return "Imp catcher";
	}

	@Override
	public int getQuestPoints() {
		return Quest.IMP_CATCHER.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		player.message("Well done. You have completed the Imp catcher quest");
		final QuestReward reward = Quest.IMP_CATCHER.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	/**
	 * // COORDS FOR KARAMJA CAVE: 425, 684
	 */
	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (n.getID() == NpcId.WIZARD_MIZGOG.id()) {
			if (player.getQuestStage(this) == 1) {
				npcsay(script, player, n, "So how are you doing finding my beads?");
				if (!player.getCarriedItems().hasCatalogID(ItemId.RED_BEAD.id(), Optional.of(false))
					&& !player.getCarriedItems().hasCatalogID(ItemId.YELLOW_BEAD.id(), Optional.of(false))
					&& !player.getCarriedItems().hasCatalogID(ItemId.BLACK_BEAD.id(), Optional.of(false))
					&& !player.getCarriedItems().hasCatalogID(ItemId.WHITE_BEAD.id(), Optional.of(false))) { // NEED TO GET INFO PROBABLY SAME
					// AS PRINCE ALI.
					say(script, player, n, "I've not found any yet");
					npcsay(script, player,
						n,
						"Well get on with it",
						"I've lost a white bead, a red bead, a black bead and a yellow bead",
						"Go kill some imps");
					return;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.RED_BEAD.id(), Optional.of(false))
					&& player.getCarriedItems().hasCatalogID(ItemId.YELLOW_BEAD.id(), Optional.of(false))
					&& player.getCarriedItems().hasCatalogID(ItemId.BLACK_BEAD.id(), Optional.of(false))
					&& player.getCarriedItems().hasCatalogID(ItemId.WHITE_BEAD.id(), Optional.of(false))) {
					say(script, player, n, "I've got all four beads",
						"It was hard work I can tell you");
					npcsay(script, player, n, "Give them here and I'll sort out a reward");
					// 5 ticks after the hand-over and after the amulet's line, the beads taken with the amulet given,
					// a deliberate deviation (design §2, U216); upstream waits 3 after each and takes the beads after
					// the first (ImpCatcher.java:79-89).
					mes(script, "You give four coloured beads to Wizard Mizgog");
					delay(script, 5);
					npcsay(script, player, n, "Here's you're reward then",
						"An Amulet of accuracy");
					mes(script, "The Wizard hands you an amulet");
					delay(script, 5);
					// The beads may be gone by the end of the talk, a deliberate deviation (design §2, U179).
					if (!ifheld(player, ItemId.RED_BEAD.id(), 1) || !ifheld(player, ItemId.YELLOW_BEAD.id(), 1) || !ifheld(player, ItemId.BLACK_BEAD.id(), 1) || !ifheld(player, ItemId.WHITE_BEAD.id(), 1)) return;
					var _ = player.getCarriedItems().remove(new Item(ItemId.RED_BEAD.id()));
					var _ = player.getCarriedItems().remove(new Item(ItemId.YELLOW_BEAD.id()));
					var _ = player.getCarriedItems().remove(new Item(ItemId.BLACK_BEAD.id()));
					var _ = player.getCarriedItems().remove(new Item(ItemId.WHITE_BEAD.id()));
					give(player, ItemId.AMULET_OF_ACCURACY.id(), 1);
					player.sendQuestComplete(script, Quests.IMP_CATCHER);
				} else if (player.getCarriedItems().hasCatalogID(ItemId.RED_BEAD.id(), Optional.of(false))
					|| player.getCarriedItems().hasCatalogID(ItemId.YELLOW_BEAD.id(), Optional.of(false))
					|| player.getCarriedItems().hasCatalogID(ItemId.BLACK_BEAD.id(), Optional.of(false))
					|| player.getCarriedItems().hasCatalogID(ItemId.WHITE_BEAD.id(), Optional.of(false))) {
					say(script, player, n, "I have found some of your beads");
					npcsay(script, player, n, "Come back when you have them all",
						"The four colours of beads I need",
						"Are red,yellow,black and white",
						"Go chase some imps");
				}

				return;
			} else if (player.getQuestStage(this) == 0) {
				npcsay(script, player, n, "Hello there");
				int choice = multi(script, player, n, "Give me a quest!",
					"Most of your friends are pretty quiet aren't they?");
				if (choice == 0) {
					npcsay(script, player, n, "Give me a quest what?");
					int choice2 = multi(script, player, n,
						"Give me a quest please",
						"Give me a quest or else",
						"Just stop messing around and give me a quest");
					if (choice2 == 0) {
						npcsay(script, player,
							n,
							"Well seeing as you asked nicely",
							"I could do with some help",
							"The wizard Grayzag next door decided he didn't like me",
							"So he cast of spell of summoning",
							"And summoned hundreds of little imps",
							"These imps stole all sorts of my things",
							"Most of these things I don't really care about",
							"They're just eggs and balls of string and things",
							"But they stole my 4 magical beads",
							"There was a red one, a yellow one, a black one and a white one",
							"These imps have now spread out all over the kingdom",
							"Could you get my beads back for me");
						say(script, player, n, "I'll try");
						player.updateQuestStage(Quests.IMP_CATCHER, 1);
					} else if (choice2 == 1) {
						npcsay(script, player, n, "Or else what? You'll attack me?",
							"Hahaha");
					} else if (choice2 == 2) {
						npcsay(script, player, n,
							"Ah now you're assuming I have one to give");
					}
				} else if (choice == 1) {
					npcsay(script, player, n,
						"Yes they've mostly got their heads in the clouds",
						"Thinking about magic");
				}
			} else if (player.getQuestStage(this) == -1) { // Complete
				say(script, player, n, "Most of your friends are pretty quiet aren't they?");
				npcsay(script, player, n, "Yes they've mostly got their heads in the clouds",
					"Thinking about magic");
				int choice = multi(script, player, n,
					"Got any more quests?",
					"Most of your friends are pretty quiet aren't they?");
				if (choice == 0)
					npcsay(script, player, n, "No Everything is good with the world today");
				else if (choice == 1)
					npcsay(script, player, n, "Yes they've mostly got their heads in the clouds",
						"Thinking about magic");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.WIZARD_MIZGOG.id();
	}
}
