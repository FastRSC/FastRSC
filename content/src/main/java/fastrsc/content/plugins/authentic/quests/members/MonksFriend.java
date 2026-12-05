package fastrsc.content.plugins.authentic.quests.members;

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
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MonksFriend implements QuestInterface, TalkNpcTrigger,
	UseNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.MONKS_FRIEND;
	}

	@Override
	public String getQuestName() {
		return "Monk's friend (members)";
	}

	@Override
	public int getQuestPoints() {
		return Quest.MONKS_FRIEND.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		player.message("Well done you have completed the monks friend quest");
		final QuestReward reward = Quest.MONKS_FRIEND.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BROTHER_CEDRIC.id() || n.getID() == NpcId.BROTHER_OMAD.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.BROTHER_OMAD.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
					say(script, player, n, "hello there");
					npcsay(script, player, n, "...yawn...oh, hello...yawn..",
						"I'm sorry, I'm just so tired..",
						"I haven't slept in a week", "It's driving me mad");
					int firstMenu = multi(script, player, n, false, //do not send over
						"Why can't you sleep, what's wrong?",
						"sorry, i'm too busy to hear your problems");
					if (firstMenu == 0) {
						say(script, player, n, "Why can't you sleep, what's wrong?");
						npcsay(script, player, n, "It's the brother Androe's son",
							"with his constant waaaaaah..waaaaaaaaah",
							" Androe said it's natural, but it's just annoying");
						say(script, player, n, "I suppose that's what kids do");
						npcsay(script, player, n, "he was fine, up until last week",
							"thieves broke in",
							"They stole his favourite sleeping blanket",
							"now he won't rest until it's returned",
							"..and that means neither can I!");
						int secondMenu = multi(script, player, n, false, //do not send over
							"Can I help at all?",
							"I'm sorry to hear that, I hope you find his blanket");
						if (secondMenu == 0) {
							say(script, player, n, "can I help at all?");
							npcsay(script, player, n, "please do, we are peaceful men",
								" but you could recover the blanket from the thieves");
							say(script, player, n, "where are they?");
							npcsay(script, player, n,
								"they hide in a secret cave in the forest",
								"..it's hidden under a ring of stones",
								"please, bring back the blanket");
							player.updateQuestStage(getQuestId(), 1);
						} else if (secondMenu == 1) {
							say(script, player, n, "I'm sorry to hear that, I hope you find his blanket");
						}
					} else if (firstMenu == 1) {
						say(script, player, n, "Sorry, I'm too busy to hear your problems");
					}
					break;
				case 1:
					say(script, player, n, "Hello ");
					npcsay(script, player, n, "...yawn...oh, hello again...yawn..",
						"..please tell me you have the blanket");
					if (player.getCarriedItems().remove(new Item(ItemId.BLANKET.id())) != -1) {
						say(script, player, n,
							"Yes I returned it from the clutches of the evil thieves");
						npcsay(script, player, n, "Really, that's excellent, well done",
							"that should cheer up Androe's son",
							"and maybe I will be able to get some rest",
							"..yawn..i'm off to bed, farewell brave traveller.");
						mes(script, "well done, you have completed part 1 of the monks friend quest");
						delay(script, 3);
						player.updateQuestStage(getQuestId(), 2);
					} else {
						say(script, player, n, "I'm afraid not");
						npcsay(script, player, n, "I need some sleep");
					}
					break;
				case 2:
					say(script, player, n, "Hello, how are you");
					npcsay(script, player, n, "much better now i'm sleeping well",
						"now I can organise the party");
					say(script, player, n, "what party?");
					npcsay(script, player, n, "Androe's son's birthday party",
						"he's going to be one year old");
					say(script, player, n, "that's sweet");
					npcsay(script, player, n, "it's also a great excuse for a drink",
						"now we just need brother Cedric to return",
						"with the wine");
					int thirdMenu = multi(script, player, n, "who's brother Cedric?",
						"enjoy it, i'll see you soon");
					if (thirdMenu == 0) {
						npcsay(script, player, n, "Cedric lives here too",
							"we sent him out three days ago",
							"to collect wine, but he didn't return",
							"he most probably got drunk",
							"and lost in the forest",
							"I don't suppose you could look for him?",
							"then we can really party");
						int fourthMenu = multi(script, player, n,
							"I've no time for that, sorry",
							"where should I look?", "can I come?");
						if (fourthMenu == 0) {
							// NOTHING
						} else if (fourthMenu == 1) {
							npcsay(script, player, n, "oh, he won't be far",
								"probably out in the forest");
							player.updateQuestStage(getQuestId(), 3);
						} else if (fourthMenu == 2) {
							npcsay(script, player, n, "of course,",
								"but we need the wine first");
							player.updateQuestStage(getQuestId(), 3);
						}
					} else if (thirdMenu == 1) {
						// NOTHING
					}

					break;
				case 3:
				case 4:
				case 5:
					say(script, player, n, "Hi there!");
					npcsay(script, player, n, "oh my, I need a drink",
						"where is that brother Cedric");
					break;
				case 6:
					say(script, player, n, "Hi Omad, Brother Cedric is on his way");
					npcsay(script, player, n, "good,good,good", "now we can party");
					player.sendQuestComplete(script, Quests.MONKS_FRIEND);
					npcsay(script, player, n, "I have little to repay you with",
						"but please, take these runestones");
					give(player, ItemId.LAW_RUNE.id(), 8);
					break;
				case -1:
					npcsay(script, player, n, "Dum dee do la la", "Hiccup", "That's good wine");
					break;
			}
		}
		else if (n.getID() == NpcId.BROTHER_CEDRIC.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
				case 2:
					say(script, player, n, "Hello");
					npcsay(script, player, n, "honey,money,woman,wine..");
					say(script, player, n, "Are you ok?");
					npcsay(script, player, n, " yesshh...hic up...beautiful..");
					say(script, player, n, "take care old monk");
					npcsay(script, player, n, "la..di..da..hic..up..");
					mes(script, "The monk has had too much to drink");
					delay(script, 3);
					break;
				case 3:
					say(script, player, n, "Brother Cedric are you okay?");
					npcsay(script, player, n, "yeesshhh, i'm very, very....",
						"..drunk..hic..up..");
					say(script, player, n, "brother Omad needs the wine..",
						"..for the party");
					npcsay(script, player, n, " oh dear, oh dear ",
						"I knew I had to do something",
						"pleashhh, find me some water",
						"once i'm sober i'll help you..",
						"..take the wine back.");
					player.updateQuestStage(getQuestId(), 4);
					break;
				case 4:
					say(script, player, n, "Are you okay?");
					npcsay(script, player, n, "...hic up..oh my head..", "..I need some water.");
					break;
				case 5:
					say(script, player, n, "Hello Cedric");
					npcsay(script, player, n, "want to help me fix the cart?");
					int cartMenu = multi(script, player, n, "Yes i'd be happy to",
						"No, not really");
					if (cartMenu == 0) {
						npcsay(script, player, n, "i need some wood");
						if (player.getCarriedItems().remove(new Item(ItemId.LOGS.id())) != -1) {
							say(script, player, n, "here you go..", "I've got some wood");
							npcsay(script, player, n, "well done, now i'll fix this cart",
								"you head back to Brother Omad",
								"Tell him i'm on my way", "I won't be long");
							player.updateQuestStage(getQuestId(), 6);
						}
					} else if (cartMenu == 1) {
						// NOTHING
					}
					break;
				case 6:
					say(script, player, n, "Hello Cedric");
					npcsay(script, player, n, "hi, i'm almost done here",
						"go tell Omad that I..", "..won't be long");
					break;
				case -1:
					npcsay(script, player, n, "Brother Oman sends you his thanks",
						"He won't be in a fit state to thank you in person any more");
					break;
			}
		}

	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.BROTHER_CEDRIC.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (npc.getID() == NpcId.BROTHER_CEDRIC.id()) {
			if (player.getQuestStage(getQuestId()) == 4 && item.getCatalogId() == ItemId.BUCKET_OF_WATER.id()) {
				thinkbubble(script, item);
				delay(script, 2);
				// The bucket may be gone by the end of the wait, a deliberate deviation (design §2, U182).
				if (player.getCarriedItems().remove(item) == -1) return;
				say(script, player, npc, "Cedric, here, drink some water");
				npcsay(script, player, npc, "oh yes, my head's starting to spin",
					"gulp...gulp");
				mes(script, "Brother Cedric drinks the water");
				delay(script, 3);
				npcsay(script, player, npc, "aah, that's better");
				mes(script, "you throw the excess water over brother Cedric");
				delay(script, 3);
				npcsay(script, player, npc, "now i just need to fix...",
					"..this cart..", "..and we can go party",
					".could you help?");
				player.updateQuestStage(getQuestId(), 5);
				int waterMenu = multi(script, player, npc,
					"No, i've helped enough monks today",
					"Yes i'd be happy to");
				if (waterMenu == 0) {
					npcsay(script, player, npc, "in that case i'd better drink..",
						"..more wine. It help's me think.");
				} else if (waterMenu == 1) {
					npcsay(script, player, npc, "i need some wood");
					if (player.getCarriedItems().remove(new Item(ItemId.LOGS.id())) != -1) {
						say(script, player, npc, "here you go..",
							"I've got some wood");
						npcsay(script, player, npc,
							"well done, now i'll fix this cart",
							"you head back to Brother Omad",
							"Tell him i'm on my way", "I won't be long");
						player.updateQuestStage(getQuestId(), 6);
					}
				}
			}
		}
	}
}
