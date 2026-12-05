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

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Dorics implements QuestInterface, TalkNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.DORICS_QUEST;
	}

	@Override
	public String getQuestName() {
		return "Doric's quest";
	}

	@Override
	public int getQuestPoints() {
		return Quest.DORICS_QUEST.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		player.message("You have completed Dorics quest");
		final QuestReward reward = Quest.DORICS_QUEST.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	private void doricDialogue(Script script, Player player, Npc n) {
		switch (player.getQuestStage(this)) {
			case 0:
				npcsay(script, player, n,
					"Hello traveller, what brings you to my humble smithy?");
				int choice = multi(script, player, n,
					"I wanted to use your anvils",
					"Mind your own business, shortstuff",
					"I was just checking out the landscape",
					"What do you make here?");
				if (choice == 0) {
					npcsay(script, player, n, "My anvils get enough work with my own use",
						"I make amulets, it takes a lot of work.",
						"If you could get me some more materials I could let you use them");
					int choice2 = multi(script, player, n, false, // Do not send to client
						"Yes I will get you materials",
						"No, hitting rocks is for the boring people, sorry.");
					if (choice2 == 0) {
						say(script, player, n, "Yes I will get you materials");
						npcsay(script, player,
							n,
							"Well, clay is what I use more than anything. I make casts",
							"Could you get me 6 clay, and 4 copper ore and 2 iron ore please?",
							"I could pay a little, and let you use my anvils");
						say(script, player, n,
							"Certainly, I will get them for you. goodbye");
						player.updateQuestStage(getQuestId(), 1);
					} else if (choice2 == 1) {
						say(script, player, n, "No, hitting rocks is for the boring people, sorry");
						npcsay(script, player, n, "That is your choice, nice to meet you anyway");
					}

				} else if (choice == 1) {
					npcsay(script, player, n,
						"How nice to meet someone with such pleasant manners",
						"Do come again when you need to shout at someone smaller than you");
				} else if (choice == 2) {
					npcsay(script, player, n,
						"We have a fine town here, it suits us very well",
						"Please enjoy your travels. And do visit my friends in their mine");
				} else if (choice == 3) {
					npcsay(script, player, n,
						"I make amulets. I am the best maker of them in Runescape");
					say(script, player, n, "Do you have any to sell?");
					npcsay(script, player, n, "Not at the moment, sorry. Try again later");
				}
				break;
			case 1:
				npcsay(script, player, n, "Have you got my materials yet traveller?");
				if (player.getCarriedItems().getInventory().countId(ItemId.CLAY.id()) >= 6
					&& player.getCarriedItems().getInventory().countId(ItemId.COPPER_ORE.id()) >= 4
					&& player.getCarriedItems().getInventory().countId(ItemId.IRON_ORE.id()) >= 2) {
					say(script, player, n, "I have everything you need");
					npcsay(script, player, n, "Many thanks, pass them here please");
					player.message("You hand the clay, copper and iron to Doric");
					// The clay or ores may be gone by the end of the talk, a deliberate deviation (design §2, U179).
					if (!ifheld(player, ItemId.CLAY.id(), 6) || !ifheld(player, ItemId.COPPER_ORE.id(), 4) || !ifheld(player, ItemId.IRON_ORE.id(), 2)) return;
					for (int i = 0; i < 6; i++) {
						var _ = player.getCarriedItems().remove(new Item(ItemId.CLAY.id()));
					}
					for (int i = 0; i < 4; i++) {
						var _ = player.getCarriedItems().remove(new Item(ItemId.COPPER_ORE.id()));
					}
					for (int i = 0; i < 2; i++) {
						var _ = player.getCarriedItems().remove(new Item(ItemId.IRON_ORE.id()));
					}

					npcsay(script, player, n, "I can spare you some coins for your trouble");

					player.message("Doric hands you 180 coins");
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.COINS.id(), 180));

					npcsay(script, player, n, "Please use my anvils any time you want");
					player.sendQuestComplete(script, Quests.DORICS_QUEST);
					player.updateQuestStage(getQuestId(), -1);

				} else {
					say(script, player, n, "Sorry, I don't have them all yet");
					npcsay(script, player, n, "Not to worry, stick at it",
						"Remember I need 6 Clay, 4 Copper ore and 2 Iron ore");
				}
				break;
			case -1:
				npcsay(script, player, n, "Hello traveller, how is your Metalworking coming along?");
				say(script, player, n, "Not too bad thanks Doric");
				npcsay(script, player, n, "Good, the love of metal is a thing close to my heart");
				break;
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (n.getID() == NpcId.DORIC.id()) {
			doricDialogue(script, player, n);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.DORIC.id();
	}
}
