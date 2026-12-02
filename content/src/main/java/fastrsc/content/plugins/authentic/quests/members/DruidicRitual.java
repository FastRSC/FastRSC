package fastrsc.content.plugins.authentic.quests.members;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Optional;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class DruidicRitual implements QuestInterface, TalkNpcTrigger,
	OpBoundTrigger,
	UseLocTrigger {

	@Override
	public int getQuestId() {
		return Quests.DRUIDIC_RITUAL;
	}

	@Override
	public String getQuestName() {
		return "Druidic ritual (members)";
	}

	@Override
	public int getQuestPoints() {
		return Quest.DRUIDIC_RITUAL.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		player.message("Well done you have completed the druidic ritual quest");
		final QuestReward reward = Quest.DRUIDIC_RITUAL.reward();
		Functions.incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		for (XPReward xpReward : reward.getXpRewards()) {
			Functions.incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.KAQEMEEX.id() || npc.getID() == NpcId.SANFEW.id();
	}

	private void kaqemeexDialogue(Script script, Player player, Npc npc, int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
					npcsay(script, "What brings you to our holy Monument");
					int first = multi(script, "Who are you?",
						"I'm in search of a quest", "Did you build this?");
					if (first == 0) {
						npcsay(script, "We are the druids of Guthix",
							"We worship our God at our famous stone circles");
						int third = multi(script, false, //do not send over
							"What about the stone circle full of dark wizards?",
							"So whats so good about Guthix",
							"Well I'll be on my way now");
						if (third == 0) {
							say(script, "What about the stone circle full of dark wizards?");
							kaqemeexDialogue(script, player, npc, kaqemeex.STONE_CIRCLE);
						} else if (third == 1) {
							say(script, "So what's so good abou Guthix?");
							npcsay(script, "Guthix is very important to this world",
								"He is the God of nature and balance",
								"He is in the trees and he is in the rock");
						} else if (third == 2) {
							say(script, "Well I'll be on my way now");
							kaqemeexDialogue(script, player, npc, kaqemeex.ON_MY_WAY_NOW);
						}
					} else if (first == 1) {
						kaqemeexDialogue(script, player, npc, kaqemeex.SEARCH_OF_QUEST);
					} else if (first == 2) {
						npcsay(script, "Well I didn't build it personally",
							"Our forebearers did",
							"The first druids of Guthix built many stone circles 800 years ago",
							"Only 2 that we know of remain",
							"And this is the only 1 we can use any more");
						int second = multi(script, "What about the stone circle full of dark wizards?",
							"I'm in search of a quest",
							"Well I'll be on my way now");
						if (second == 0) {
							kaqemeexDialogue(script, player, npc, kaqemeex.STONE_CIRCLE);
						} else if (second == 1) {
							kaqemeexDialogue(script, player, npc, kaqemeex.SEARCH_OF_QUEST);
						} else if (second == 2) {
							kaqemeexDialogue(script, player, npc, kaqemeex.ON_MY_WAY_NOW);
						}
					}
					break;
				case 1:
				case 2:
					say(script, "Hello again");
					npcsay(script, "You need to speak to Sanfew in the village south of here",
						"To continue with your quest");
					break;
				case 3:
					npcsay(script, "I've heard you were very helpful to Sanfew");
					npcsay(script, "I will teach you the herblaw you need to know now");
					player.sendQuestComplete(script, Quests.DRUIDIC_RITUAL);
					break;
				case -1:
					npcsay(script, "Hello how is the herblaw going?");
					int endMenu = multi(script, "Very well thankyou", "I need more practice at it");
					if (endMenu == 0) {
						// Herblaw cape
						if (Functions.config(script).WANT_CUSTOM_SPRITES && player.getSkills().getMaxStat(Skill.HERBLAW.id()) >= 99) {
							npcsay(script, "Very well indeed!",
								"It looks like you have mastered Herblaw!",
								"For this achievement, I'd be willing to sell you a Herblaw cape",
								"Like the one I'm wearing",
								"I can sell you one for 99,000 coins");
							int choice = 1;
							// Loop until they either agree to buy the cape, decline, or leave
							while (choice == 1) {
								npcsay(script, "Would you like one?");
								choice = multi(script, "Definitely!", "What does it do?", "No thankyou");
								if (choice == 1) {
									npcsay(script, "This cape is blessed by Guthix",
										"It gives you a chance to save ingredients while mixing potions",
										"Comes in quite handy");
								}
							}
							if (choice == 0) {
								if (ifheld(script, ItemId.COINS.id(), 99000)) {
									mes(script, "You give Kaqemeex the gold");
									remove(script, ItemId.COINS.id(), 99000);
									delay(script, 3);
									mes(script, "He gives you a Herblaw cape in return");
									give(script, ItemId.HERBLAW_CAPE.id(), 1);
									delay(script, 3);
									npcsay(script, "May Guthix guide you");
								} else {
									npcsay(script, "I'm sorry friend, it looks like you don't have enough coins on you.");
								}
							}

						}
					} else if (endMenu == 1) {
						// NOTHING
					}
					break;
			}
		}
		switch (cID) {
			case kaqemeex.SEARCH_OF_QUEST:
				npcsay(script, "I think I may have a worthwhile quest for you actually",
					"I don't know if you are familair withe the stone circle south of Varrock");
				kaqemeexDialogue(script, player, npc, kaqemeex.STONE_CIRCLE);
				break;
			case kaqemeex.STONE_CIRCLE:
				npcsay(script, "That used to be our stone circle",
					"Unfortunatley  many years ago dark wizards cast a wicked spell on it",
					"Corrupting it for their own evil purposes",
					"and making it useless for us",
					"We need someone who will go on a quest for us",
					"to help us purify the circle of Varrock");
				int four = multi(script, false, //do not send over
					"Ok, I will try and help",
					"No that doesn't sound very interesting",
					"So is there anything in this for me?");
				if (four == 0) {
					say(script, "Ok I will try and help");
					npcsay(script, "Ok go and speak to our Elder druid, Sanfew",
						"He lives in our village to the south of here",
						"He knows better what we need than I");
					player.updateQuestStage(getQuestId(), 1);
				} else if (four == 1) {
					say(script, "No that doesn't sound very interesting");
					npcsay(script, "Well suit yourself, we'll have to find someone else");
				} else if (four == 2) {
					say(script, "So is there anything in this for me?");
					npcsay(script, "We are skilled in the art of herblaw",
						"We can teach you some of our skill if you complete your quest");
					int five = multi(script, false, //do not send over
						"Ok, I will try and help",
						"No that doesn't sound very interesting");
					if (five == 0) {
						say(script, "Ok I will try and help");
						npcsay(script, "Ok go and speak to our Elder druid, Sanfew");
						player.updateQuestStage(getQuestId(), 1);
					} else if (five == 1) {
						say(script, "No that doesn't sound very interesting");
						npcsay(script, "Well suit yourself, we'll have to find someone else");
					}
				}
				break;
			case kaqemeex.ON_MY_WAY_NOW:
				npcsay(script, "good bye");
				break;
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.KAQEMEEX.id()) {
			kaqemeexDialogue(script, player, npc, -1);
		}
		else if (npc.getID() == NpcId.SANFEW.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
					npcsay(script, "What can I do for you young 'un?");
					int first = multi(script, "I've heard you druids might be able to teach me herblaw",
						"Actually I don't need to speak to you");
					if (first == 0) {
						npcsay(script, "You should go to speak to kaqemeex",
							"He is probably our best teacher of herblaw at the moment",
							"I believe he is at our stone circle to the north of here");
					} else if (first == 1) {
						mes(script, "Sanfew grunts");
						delay(script, 3);
					}
					break;
				case 1:
					npcsay(script, "What can I do for you young 'un?");
					first = multi(script, "I've been sent to help purify the varrock stone circle",
						"Actually I don't need to speak to you");
					if (first == 0) {
						npcsay(script, "Well what I'm struggling with",
							"Is the meats I needed for the sacrifice to Guthix",
							"I need the raw meat from 4 different animals",
							"Which all need to be dipped in the cauldron of thunder");
						int second = multi(script, false, //do not send over
							"Where can I find this cauldron?",
							"Ok I'll do that then");
						if (second == 0) {
							say(script, "Where can I find this cauldron");
							npcsay(script, "It is in the mysterious underground halls",
								"which are somewhere in the woods to the south of here");
							player.updateQuestStage(getQuestId(), 2);
						} else if (second == 1) {
							say(script, "Ok I'll do that then");
							player.updateQuestStage(getQuestId(), 2);
						}
					} else if (first == 1) {
						mes(script, "Sanfew grunts");
						delay(script, 3);
					}
					break;
				case 2:
					npcsay(script, "Have you got what I need yet?");
					if (player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_CHICKEN_MEAT.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_BEAR_MEAT.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_RAT_MEAT.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_BEEF.id(), Optional.of(false))) {
						say(script, "Yes I have everything");
						mes(script, "You give the meats to Sanfew");
						delay(script, 3);
						// The meats may be gone by the end of the wait, a deliberate deviation (design §2, U182).
						if (!player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_CHICKEN_MEAT.id(), Optional.of(false))
							|| !player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_BEAR_MEAT.id(), Optional.of(false))
							|| !player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_RAT_MEAT.id(), Optional.of(false))
							|| !player.getCarriedItems().hasCatalogID(ItemId.ENCHANTED_BEEF.id(), Optional.of(false))) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.ENCHANTED_CHICKEN_MEAT.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.ENCHANTED_BEAR_MEAT.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.ENCHANTED_RAT_MEAT.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.ENCHANTED_BEEF.id()));
						npcsay(script, "thank you, that has brought us much closer to reclaiming our stone circle",
							"Now go and talk to kaqemeex",
							"He will show you what you need to know about herblaw");
						player.updateQuestStage(getQuestId(), 3);
					} else {
						say(script, "no not yet");
						int menu = multi(script, "What was I meant to be doing again?",
							"I'll get on with it");
						if (menu == 0) {
							npcsay(script, "I need the raw meat from 4 different animals",
								"Which all need to be dipped in the cauldron of thunder");
							int secondMenu = multi(script, false, //do not send over
								"Where can I find this cauldron?",
								"Ok I'll do that then");
							if (secondMenu == 0) {
								say(script, "Where can I find this cauldron");
								npcsay(script, "It is in the mysterious underground halls",
									"which are somewhere in the woods to the south of here");
							} else if (secondMenu == 1) {
								say(script, "Ok I'll do that then");
							}
						} else if (menu == 1) {
							// NOTHING
						}
					}
					break;
				case 3:
				case -1:
					npcsay(script, "What can I do for you young 'un?");
					int finalMenu = multi(script, "Have you any more work for me, to help reclaim the circle?",
						"Actually I don't need to speak to you");
					if (finalMenu == 0) {
						npcsay(script, "Not at the moment",
							"I need to make some more preparations myself now");
					} else if (finalMenu == 1) {
						mes(script, "Sanfew grunts");
						delay(script, 3);
					}
					break;
			}
		}

	}

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return (obj.getID() == 63 && obj.getY() == 3332) || (obj.getID() == 64 && (obj.getY() == 3336 || obj.getY() == 3332));
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (obj.getID() == 63 && obj.getY() == 3332) {
			Npc suit = player.getWorld().getNpc(NpcId.SUIT_OF_ARMOUR.id(), 374, 374, 3330, 3334);
			if (suit != null && !(player.getX() <= 373)) {
				player.message("Suddenly the suit of armour comes to life!");
				suit.setChasing(player);
			} else {
				Functions.doDoor(obj, player);
			}
		}
		else if (obj.getID() == 64 && (obj.getY() == 3336 || obj.getY() == 3332)) {
			Functions.doDoor(obj, player);
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == 236 &&
				(item.getCatalogId() == ItemId.RAW_CHICKEN.id() || item.getCatalogId() == ItemId.RAW_RAT_MEAT.id()
				|| item.getCatalogId() == ItemId.RAW_BEEF.id() || item.getCatalogId() == ItemId.RAW_BEAR_MEAT.id());
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == 236 &&
				(item.getCatalogId() == ItemId.RAW_CHICKEN.id() || item.getCatalogId() == ItemId.RAW_RAT_MEAT.id()
				|| item.getCatalogId() == ItemId.RAW_BEEF.id() || item.getCatalogId() == ItemId.RAW_BEAR_MEAT.id())) {
			if (player.getQuestStage(this) <= 0) {
				player.playerServerMessage(MessageType.QUEST,"Nothing interesting happens");
				return;
			}

			if (item.getCatalogId() == ItemId.RAW_CHICKEN.id()) {
				mes(script, "You dip the chicken in the cauldron");
				delay(script, 3);
				// The raw chicken may be gone by the end of the dip, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.RAW_CHICKEN.id())) == -1) return;

				give(script, ItemId.ENCHANTED_CHICKEN_MEAT.id(), 1);
			}
			else if (item.getCatalogId() == ItemId.RAW_BEAR_MEAT.id()) {
				mes(script, "You dip the bear meat in the cauldron");
				delay(script, 3);
				// The bear meat may be gone by the end of the dip, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.RAW_BEAR_MEAT.id())) == -1) return;

				give(script, ItemId.ENCHANTED_BEAR_MEAT.id(), 1);
			}
			else if (item.getCatalogId() == ItemId.RAW_RAT_MEAT.id()) {
				mes(script, "You dip the rat meat in the cauldron");
				delay(script, 3);
				// The rat meat may be gone by the end of the dip, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.RAW_RAT_MEAT.id())) == -1) return;

				give(script, ItemId.ENCHANTED_RAT_MEAT.id(), 1);
			}
			else if (item.getCatalogId() == ItemId.RAW_BEEF.id()) {
				mes(script, "You dip the beef in the cauldron");
				delay(script, 3);
				// The beef may be gone by the end of the dip, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.RAW_BEEF.id())) == -1) return;

				give(script, ItemId.ENCHANTED_BEEF.id(), 1);
			}
		}
	}

	class kaqemeex {
		public static final int STONE_CIRCLE = 0;
		public static final int ON_MY_WAY_NOW = 1;
		public static final int SEARCH_OF_QUEST = 2;
	}
}
