package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.NpcId;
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

public class CooksAssistant implements QuestInterface, TalkNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.COOKS_ASSISTANT;
	}

	@Override
	public String getQuestName() {
		return "Cook's assistant";
	}

	@Override
	public int getQuestPoints() {
		return Quest.COOKS_ASSISTANT.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		player.message("Well done. You have completed the cook's assistant quest");
		final QuestReward reward = Quest.COOKS_ASSISTANT.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	private void cookDialogue(Script script, Player player, Npc n, int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
					npcsay(script, player, n, "What am I to do?");
					int choice = multi(script, player, n, "What's wrong?",
						"Well you could give me all your money",
						"You don't look very happy", "Nice hat");
					if (choice == 0) {
						cookDialogue(script, player, n, Cook.TERRIBLE_MESS);
					} else if (choice == 1) {
						npcsay(script, player, n, "HaHa very funny");
					} else if (choice == 2) {
						npcsay(script, player, n, "No, i'm not");
						int choice2 = multi(script, player, n,
							"What's wrong?",
							"I'd take the rest of the day off if I were you");
						if (choice2 == 0) {
							cookDialogue(script, player, n, Cook.TERRIBLE_MESS);
						} else if (choice2 == 1) {
							npcsay(script, player, n, "No, that's the worst thing I could do - I'd get in terrible trouble");
							say(script, player, n, "What's wrong?");
							cookDialogue(script, player, n, Cook.TERRIBLE_MESS);
						}
					} else if (choice == 3) {
						npcsay(script, player, n, "Err thank you -it's a pretty ordinary cooks hat really");
					}
					break;
				case 1:
					npcsay(script, player, n, "How are you getting on with finding the ingredients?");
					if (player.getCarriedItems().hasCatalogID(ItemId.EGG.id())
						&& player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id())
						&& player.getCarriedItems().hasCatalogID(ItemId.MILK.id())) {
						say(script, player, n,
							"I now have everything you need for your cake",
							"Milk, flour, and an egg!");
						npcsay(script, player, n, "I am saved thankyou!");
						mes(script, "You give some milk, an egg and some flour to the cook");
						// 5 ticks to the hand-in, a deliberate deviation (design §2, U216); upstream waits 3
						// (CooksAssistant.java:87).
						delay(script, 5);
						// The ingredients may be gone by the end of the talk, a deliberate deviation (design §2, U182).
						if (!player.getCarriedItems().hasCatalogID(ItemId.EGG.id())
							|| !player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id())
							|| !player.getCarriedItems().hasCatalogID(ItemId.MILK.id())) return;
						// The milk, the flour, then the egg, as the recordings show, where upstream takes the egg first and the
						// milk last (CooksAssistant.java:88-90), a deliberate deviation (design §2, U222).
						var _ = player.getCarriedItems().remove(new Item(ItemId.MILK.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.POT_OF_FLOUR.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.EGG.id()));
						player.sendQuestComplete(script, Quests.COOKS_ASSISTANT);
						player.updateQuestStage(getQuestId(), -1);

					} else if (player.getCarriedItems().hasCatalogID(ItemId.EGG.id())
						|| player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id())
						|| player.getCarriedItems().hasCatalogID(ItemId.MILK.id())) {

						say(script, player, n, "I have found some of the things you asked for:");
						if (player.getCarriedItems().hasCatalogID(ItemId.MILK.id()))
							say(script, player, n, "I have some milk");
						if (player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id()))
							say(script, player, n, "I have some flour");
						if (player.getCarriedItems().hasCatalogID(ItemId.EGG.id()))
							say(script, player, n, "I have an egg");

						npcsay(script, player, n, "Great, but can you get the other ingredients as well?",
								"You still need to find");
						if (!player.getCarriedItems().hasCatalogID(ItemId.MILK.id()))
							npcsay(script, player, n, "Some milk");
						if (!player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id()))
							npcsay(script, player, n, "Some flour");
						if (!player.getCarriedItems().hasCatalogID(ItemId.EGG.id()))
							npcsay(script, player, n, "An egg");

						say(script, player, n, "OK I'll try and find that for you");

					} else {
						say(script, player, n, "I'm afraid I don't have any yet!");
						npcsay(script, player, n, "Oh dear oh dear!",
							"I need flour, eggs, and milk",
							"Without them I am doomed!");
					}
					break;
				case -1:
					npcsay(script, player, n, "Hello friend, how is the adventuring going?");
					int choice4 = multi(script, player, n,
						"I am getting strong and mighty", "I keep on dying",
						"Nice hat", "Can I use your range?");
					if (choice4 == 0) {
						npcsay(script, player, n, "Glad to hear it");
					} else if (choice4 == 1) {
						npcsay(script, player, n,
							"Ah well at least you keep coming back to life!");
					} else if (choice4 == 2) {
						npcsay(script, player, n,
							"Err thank you -it's a pretty ordinary cooks hat really");
					} else if (choice4 == 3) {
						npcsay(script, player, n, "Go ahead", "It's a very good range",
							"It's easier to use than most other ranges");
					}
					break;
			}
		} else if (cID == Cook.TERRIBLE_MESS) {
			npcsay(script, player,
				n,
				"Ooh dear I'm in a terrible mess",
				"It's the duke's birthday today",
				"I'm meant to be making him a big cake for this evening",
				"Unfortunately, I've forgotten to buy some of the ingredients",
				"I'll never get them in time now",
				"I don't suppose you could help me?");
			int choice = multi(script, player, n, "Yes, I'll help you",
				"No, I don't feel like it. Maybe later");
			if (choice == 0) {
				npcsay(script, player, n, "Oh thank you, thank you",
					"I need milk, eggs and flour",
					"I'd be very grateful if you can get them to me");
				player.updateQuestStage(getQuestId(), 1);
			} else if (choice == 1) {
				npcsay(script, player, n, "OK, suit yourself");
			}
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (n.getID() == NpcId.COOK.id()) {
			cookDialogue(script, player, n, -1);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.COOK.id();
	}

	class Cook {
		public static final int TERRIBLE_MESS = 0;
	}
}
