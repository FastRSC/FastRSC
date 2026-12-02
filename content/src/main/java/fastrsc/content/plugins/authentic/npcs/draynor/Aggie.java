package fastrsc.content.plugins.authentic.npcs.draynor;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.quests.free.PeelingTheOnion;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.config;
import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.plugins.custom.minigames.micetomeetyou.MiceQuestStates.*;
import fastrsc.content.runtime.Script;

public final class Aggie implements TalkNpcTrigger {

	private static final int SKIN_PASTE = 0;
	private static final int FROGS = 1;
	private static final int MADWITCH = 2;

	private static final int RED_DYE = 4;
	private static final int DONT_HAVE = 5;
	private static final int WITHOUT_DYE = 6;
	private static final int YELLOW_DYE = 7;
	private static final int BLUE_DYE = 8;
	private static final int DYES = 9;
	private static final int MAKEME = 10;
	private static final int HAPPY = 11;
	private static final int OGRE_EARS = 12;

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		if (PeelingTheOnion.aggieHasDialogue(script, player)) {
			PeelingTheOnion.aggieDialogue(script, player, npc);
			return;
		}

		if (config(script).MICE_TO_MEET_YOU_EVENT && player.getCache().hasKey("mice_to_meet_you")) {
			int queststate = player.getCache().getInt("mice_to_meet_you");
			if (queststate >= EAK_IS_IMMORTAL && queststate <= AGGIE_HAS_GIVEN_PIE)  {
				miceToMeetYou(script, player, npc, queststate);
				return;
			}
		}

		aggieDialogue(script, player, npc, -1);
	}

	public static void aggieDialogue(Script script, final Player player, final Npc npc, int cID) {
		if (cID == -1) {
			npcsay(script, "What can I help you with?");
			if (player.getQuestStage(Quests.PRINCE_ALI_RESCUE) == 2) {
				int choice = multi(script, "Could you think of a way to make pink skin paste",
					"What could you make for me",
					"Cool, do you turn people into frogs?",
					"You mad old witch, you can't help me",
					"Can you make dyes for me please");
				if (choice == 0) {
					aggieDialogue(script, player, npc, Aggie.SKIN_PASTE);
				} else if (choice == 1) {
					aggieDialogue(script, player, npc, Aggie.MAKEME);
				} else if (choice == 2) {
					aggieDialogue(script, player, npc, Aggie.FROGS);
				} else if (choice == 3) {
					aggieDialogue(script, player, npc, Aggie.MADWITCH);
				} else if (choice == 4) {
					aggieDialogue(script, player, npc, Aggie.DYES);
				}
			} else {
				int choiceOther = multi(script, "What could you make for me",
					"Cool, do you turn people into frogs?",
					"You mad old witch, you can't help me",
					"Can you make dyes for me please");
				if (choiceOther == 0) {
					aggieDialogue(script, player, npc, Aggie.MAKEME);
				} else if (choiceOther == 1) {
					aggieDialogue(script, player, npc, Aggie.FROGS);
				} else if (choiceOther == 2) {
					aggieDialogue(script, player, npc, Aggie.MADWITCH);
				} else if (choiceOther == 3) {
					aggieDialogue(script, player, npc, Aggie.DYES);
				}
			}

			return;
		}
		switch (cID) {
			case Aggie.DYES:
				npcsay(script, "What sort of dye would you like? Red, yellow or Blue?");
				int menu13 = multi(script, "What do you need to make some red dye please",
					"What do you need to make some yellow dye please",
					"What do you need to make some blue dye please",
					"No thanks, I am happy the colour I am");
				if (menu13 == 0) {
					aggieDialogue(script, player, npc, Aggie.RED_DYE);
				} else if (menu13 == 1) {
					aggieDialogue(script, player, npc, Aggie.YELLOW_DYE);
				} else if (menu13 == 2) {
					aggieDialogue(script, player, npc, Aggie.BLUE_DYE);
				} else if (menu13 == 3) {
					aggieDialogue(script, player, npc, Aggie.HAPPY);
				}
				break;
			case Aggie.SKIN_PASTE:
				if (player.getCarriedItems().hasCatalogID(ItemId.ASHES.id(), Optional.of(false))
					&& (player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id(), Optional.of(false))
					|| player.getCarriedItems().hasCatalogID(ItemId.FLOUR.id(), Optional.of(false)))
					&& (player.getCarriedItems().hasCatalogID(ItemId.BUCKET_OF_WATER.id(), Optional.of(false))
					|| player.getCarriedItems().hasCatalogID(ItemId.JUG_OF_WATER.id(), Optional.of(false)))
					&& player.getCarriedItems().hasCatalogID(ItemId.REDBERRIES.id(), Optional.of(false))) {
					npcsay(script, "Yes I can, you have the ingredients for it already");
					npcsay(script, "Would you like me to mix you some?");
					int menu = multi(script, false, //do not send over
						"Yes please, mix me some skin paste",
						"No thankyou, I don't need paste");
					if (menu == 0) {
						say(script, "Yes please, mix me some skin paste");
						npcsay(script, "That should be simple, hand the things to Aggie then");
						mes(script, "You hand ash, flour, water and redberries to Aggie");
						delay(script, 3);
						mes(script, "She tips it into a cauldron and mutters some words");
						delay(script, 3);
						// The ingredients may be gone by the end of the wait, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.ASHES.id(), 1)
							|| (!ifheld(script, ItemId.POT_OF_FLOUR.id(), 1) && !ifheld(script, ItemId.FLOUR.id(), 1))
							|| (!ifheld(script, ItemId.BUCKET_OF_WATER.id(), 1) && !ifheld(script, ItemId.JUG_OF_WATER.id(), 1))
							|| !ifheld(script, ItemId.REDBERRIES.id(), 1)) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.ASHES.id()));
						if (player.getCarriedItems().remove(new Item(ItemId.POT_OF_FLOUR.id())) == -1) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.FLOUR.id()));
						}
						if (player.getCarriedItems().remove(new Item(ItemId.BUCKET_OF_WATER.id())) == -1) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.JUG_OF_WATER.id()));
						}
						var _ = player.getCarriedItems().remove(new Item(ItemId.REDBERRIES.id()));
						npcsay(script, "Tourniquet, Fenderbaum, Tottenham, MonsterMunch, MarbleArch");
						mes(script, "Aggie hands you the skin paste");
						delay(script, 3);
						give(script, ItemId.PASTE.id(), 1);
						npcsay(script, "There you go dearie, your skin potion",
							"That will make you look good at the Varrock dances");
					} else if (menu == 1) {
						say(script, "No thank you, I don't need skin paste");
						npcsay(script, "Okay dearie, thats always your choice");
					}
				} else {
					npcsay(script, "Why, its one of my most popular potions",
						"The women here, they like to have smooth looking skin",
						"(and I must admit, some of the men buy it too)",
						"I can make it for you, just get me whats needed");
					say(script, "What do you need to make it?");
					npcsay(script, "Well deary, you need a base for the paste",
						"That's a mix of ash, flour and water",
						"Then you need red berries to colour it as you want",
						"bring me those four items and I will make you some");
				}
				break;
			case Aggie.FROGS:
				npcsay(script, "Oh, not for years, but if you meet a talking chicken,",
					"You have probably met the professor in the Manor north of here",
					"A few years ago it was flying fish, that machine is a menace");
				break;
			case Aggie.MADWITCH:
				npcsay(script, "Oh, you like to call a witch names, do you?");
				if (ifheld(script, ItemId.COINS.id(), 20)) {
					mes(script, "Aggie waves her hands about, and you seem to be 20 coins poorer");
					delay(script, 3);
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20));
					npcsay(script, "Thats a fine for insulting a witch, you should learn some respect");
				} else if (player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id(), Optional.of(false))) {
					mes(script, "Aggie waves her hands near you, and you seem to have lost some flour");
					delay(script, 3);
					var _ = player.getCarriedItems().remove(new Item(ItemId.POT_OF_FLOUR.id()));
					npcsay(script, "Thankyou for your kind present of flour",
						"I am sure you never meant to insult me");
				} else {
					npcsay(script, "You should be careful about insulting a Witch",
						"You never know what shape you could wake up in");
				}
				break;
			case Aggie.MAKEME:
				npcsay(script, "I mostly just make what I find pretty",
					"I sometimes make dye for the womens clothes, brighten the place up",
					"I can make red,yellow and blue dyes would u like some");
				int menu2;
				if (player.getQuestStage(Quests.PEELING_THE_ONION) == -1) {
					menu2 = multi(script, "What do you need to make some red dye please",
						"What do you need to make some yellow dye please",
						"What do you need to make some blue dye please",
						"No thanks, I am happy the colour I am",
						"Could you make me some more yellowgreen clay actually?");
				} else {
					menu2 = multi(script, "What do you need to make some red dye please",
						"What do you need to make some yellow dye please",
						"What do you need to make some blue dye please",
						"No thanks, I am happy the colour I am");
				}
				if (menu2 == 0) {
					aggieDialogue(script, player, npc, Aggie.RED_DYE);
				} else if (menu2 == 1) {
					aggieDialogue(script, player, npc, Aggie.YELLOW_DYE);
				} else if (menu2 == 2) {
					aggieDialogue(script, player, npc, Aggie.BLUE_DYE);
				} else if (menu2 == 3) {
					aggieDialogue(script, player, npc, Aggie.HAPPY);
				} else if (menu2 == 4 && player.getQuestStage(Quests.PEELING_THE_ONION) == -1) {
					aggieDialogue(script, player, npc, Aggie.OGRE_EARS);
				}
				break;
			case Aggie.YELLOW_DYE:
				npcsay(script, "Yellow is a strange colour to get, comes from onion skins",
					"I need 2 onions, and 5 coins to make yellow");
				int menu4 = multi(script, false, //do not send over
					"Okay, make me some yellow dye please",
					"I don't think I have all the ingredients yet",
					"I can do without dye at that price");
				if (menu4 == 0) {
					if (!ifheld(script, ItemId.ONION.id(), 2)) {
						mes(script, "You don't have enough onions to make the yellow dye!");
						delay(script, 3);
					} else if (!ifheld(script, ItemId.COINS.id(), 5)) {
						mes(script, "You don't have enough coins to pay for the dye!");
						delay(script, 3);
					} else {
						say(script, "Okay, make me some yellow dye please");
						mes(script, "You hand the onions and payment to Aggie");
						delay(script, 3);
						// The onions or the coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.ONION.id(), 2) || !ifheld(script, ItemId.COINS.id(), 5)) return;
						for (int i = 0; i < 2; i++) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.ONION.id()));
						}
						var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 5));
						mes(script, "she takes a yellow bottle from nowhere and hands it to you");
						delay(script, 3);
						give(script, ItemId.YELLOWDYE.id(), 1);
					}
				} else if (menu4 == 1) {
					say(script, "I don't think I have all the ingredients yet");
					aggieDialogue(script, player, npc, Aggie.DONT_HAVE);
				} else if (menu4 == 2) {
					say(script, "I can do without dye at that price");
					aggieDialogue(script, player, npc, Aggie.WITHOUT_DYE);
				}
				break;
			case Aggie.RED_DYE:
				npcsay(script, "3 lots of Red berries, and 5 coins, to you");
				int menu3 = multi(script, false, //do not send over
					"Okay, make me some red dye please",
					"I don't think I have all the ingredients yet",
					"I can do without dye at that price");
				if (menu3 == 0) {
					if (!ifheld(script, ItemId.REDBERRIES.id(), 3)) {
						mes(script, "You don't have enough berries to make the red dye!");
						delay(script, 3);
					} else if (!ifheld(script, ItemId.COINS.id(), 5)) {
						mes(script, "You don't have enough coins to pay for the dye!");
						delay(script, 3);
					} else {
						say(script, "Okay, make me some red dye please");
						mes(script, "You hand the berries and payment to Aggie");
						delay(script, 3);
						// The berries or the coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.REDBERRIES.id(), 3) || !ifheld(script, ItemId.COINS.id(), 5)) return;
						for (int i = 0; i < 3; i++) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.REDBERRIES.id()));
						}
						var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 5));
						mes(script, "she takes a red bottle from nowhere and hands it to you");
						delay(script, 3);
						give(script, ItemId.REDDYE.id(), 1);
					}
				} else if (menu3 == 1) {
					say(script, "I don't think I have all the ingredients yet");
					aggieDialogue(script, player, npc, Aggie.DONT_HAVE);
				} else if (menu3 == 2) {
					say(script, "I can do without dye at that price");
					aggieDialogue(script, player, npc, Aggie.WITHOUT_DYE);
				}
				break;
			case Aggie.BLUE_DYE:
				npcsay(script, "2 woad leaves, and 5 coins, to you");
				int menu6 = multi(script, false, //do not send over
					"Okay, make me some blue dye please",
					"I don't think I have all the ingredients yet",
					"I can do without dye at that price");
				if (menu6 == 0) {
					if (!ifheld(script, ItemId.WOAD_LEAF.id(), 2)) {
						mes(script, "You don't have enough woad leaves to make the blue dye!");
						delay(script, 3);
					} else if (!ifheld(script, ItemId.COINS.id(), 5)) {
						mes(script, "You don't have enough coins to pay for the dye!");
						delay(script, 3);
					} else {
						say(script, "Okay, make me some blue dye please");
						mes(script, "You hand the woad leaves and payment to Aggie");
						delay(script, 3);
						// The woad leaves or the coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.WOAD_LEAF.id(), 2) || !ifheld(script, ItemId.COINS.id(), 5)) return;
						for (int i = 0; i < 2; i++) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.WOAD_LEAF.id()));
						}
						var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 5));
						mes(script, "she takes a blue bottle from nowhere and hands it to you");
						delay(script, 3);
						give(script, ItemId.BLUEDYE.id(), 1);
					}
				} else if (menu6 == 1) {
					say(script, "I don't think I have all the ingredients yet");
					say(script, "Where on earth am I meant to find woad leaves?");
					npcsay(script, "I'm not entirely sure",
						"I used to go and nab the stuff from the public gardens in Falador",
						"It hasn't been growing there recently though");
				} else if (menu6 == 2) {
					say(script, "I can do without dye at that price");
					aggieDialogue(script, player, npc, Aggie.WITHOUT_DYE);
				}
				break;
			case Aggie.DONT_HAVE:
				npcsay(script, "You know what you need to get now, come back when you have them",
					"goodbye for now");
				break;
			case Aggie.WITHOUT_DYE:
				npcsay(script, "Thats your choice, but I would think you have killed for less",
					"I can see it in your eyes");
				break;
			case Aggie.HAPPY:
				npcsay(script, "You are easily pleased with yourself then",
					"when you need dyes, come to me");
				break;
			case Aggie.OGRE_EARS:
				PeelingTheOnion.makeAnotherClay(script, player, npc, true);
				break;
		}
	}

	private void miceToMeetYou(Script script, final Player player, final Npc npc, final int queststate) {
		if (!ifheld(script, ItemId.EAK_THE_MOUSE.id(), 1)) {
			mes(script, "Oh no! You seem to have lost Eak!"); // TODO: hmm
			delay(script, 3);
			mes(script, "Maybe you should go back to Hetty");
			delay(script, 3);
			mes(script, "And see if she knows where to find them");
			return;
		}

		switch (queststate) {
			case EAK_IS_IMMORTAL: {
				if (player.getCache().hasKey("aggie_met_eak_earlier")) {
					npcsay(script, "I don't know Death very well",
						"So you had ought to go see if there's anything you can find",
						"at their place to figure out why he's bumming around Varrock.");
					mes(script, "@yel@Eak the Mouse: Okej then, thanks");
				} else {
					npcsay(script, "What can I help you with?");
					mes(script, "Before you can open your mouth, Eak starts talking");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: Hello!");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: Betty told us to come to you for ideas on how to get Death");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: to stop killing all the rats");
					delay(script, 3);
					player.getCache().store("aggie_met_eak_earlier", true);
					npcsay(script, "Oh, yes, I can see that you have indeed met Betty.");
					npcsay(script, "And Hetty too it smells like.");
					npcsay(script, "Well. I would love if you were able to help us get");
					npcsay(script, "a good supply of Rat tails again.");
					npcsay(script, "But I don't know Death very well.",
						"So you had ought to go see if there's anything you can find",
						"at their place to figure out why he's bumming around Varrock.");
					mes(script, "@yel@Eak the Mouse: Okej then, thanks");
				}
				return;
			}
			case EAK_HAS_COMPLETED_RECON: {
				mes(script, "Surely, you're at least a little curious about what Eak has to say?");
				return;
			}
			case EAK_HAS_TOLD_PLAYER_RECON_INFO: {
				npcsay(script, "Hello, my precious",
					"How can I help you");
				mes(script, "Before you can open your mouth, Eak starts talking");
				delay(script, 3);
				mes(script, "@yel@Eak the Mouse: Betty said that we should come to you");
				delay(script, 3);
				mes(script, "@yel@Eak the Mouse: once we gathered some information on Death");
				delay(script, 3);
				if (player.getCache().hasKey("aggie_met_eak_earlier")) {
					npcsay(script, "Yes indeed, my cute little friend",
						"Tell me what you found");
				} else {
					npcsay(script, "Oh, yes, I can see that you have indeed met Betty.");
					npcsay(script, "And Hetty too it smells like");
					npcsay(script, "Well. I would love if you were able to help us get");
					npcsay(script, "a good supply of Rat tails again.");
					npcsay(script, "So then, my cute little friend,",
						"Tell me what you found");
				}
				mes(script, "Eak tells Aggie about the pumpkins and the bills");
				delay(script, 3);
				npcsay(script, "I see",
					"Well, it sounds to me like Death has hit a rough spot in life.",
					"He used to live in a great mansion with his parents",
					"But it seems like he's had to downsize",
					"So he moved to the Varrock slums",
					"And for whatever reason, started killing all the rodents");
				mes(script, "Aggie thinks hard for a few moments");
				delay(script, 3);
				npcsay(script, "There were a lot of pumpkins you say, Eak?");
				mes(script, "@yel@Eak the Mouse: Yes, those seemed to be some of his only possessions");
				delay(script, 3);
				npcsay(script, "I've got it! What if you convinced Death to start selling pumpkin pies",
					"That way he can make enough money to move out of the slums",
					"We should whip one up so that we can pitch the idea to him");
				int option = multi(script, "Here it comes", "Alright, I'll go get the ingredients");
				if (option == -1) return;
				else if (option == 0) {
					npcsay(script, "Here what comes?");
					say(script, "You're going to ask me to go and get the ingredients to make the pie");
				}
				npcsay(script, "Oh I don't need you to do that",
					"As luck would have it, I just got done making one");
				mes(script, "Aggie hands you a pumpkin pie");
				give(script, ItemId.PUMPKIN_PIE.id(), 1);
				delay(script, 3);
				npcsay(script, "Take that on over to Death",
					"See if you can convince him to leave",
					"And don't eat it!");
				setvar(script, "mice_to_meet_you", AGGIE_HAS_GIVEN_PIE);
				setvar(script, "pumpkin_pies_given", 1);
				return;
			}
			case AGGIE_HAS_GIVEN_PIE: {
				if (ifheld(script, ItemId.PUMPKIN_PIE.id(), 1)) {
					npcsay(script, "Take that on over to Death now, my dear",
						"Don't doddle");
				} else {
					int piesGiven = player.getCache().getInt("pumpkin_pies_given");
					if (piesGiven < 3) {
						say(script, "I accidentally lost the pie");
						npcsay(script, "Lost it?!",
							"You mean ate it, I'm sure!",
							"Here, take another one",
							"But don't lose it!",
							"Pumpkins don't grow on trees, you know");
						give(script, ItemId.PUMPKIN_PIE.id(), 1);
						setvar(script, "pumpkin_pies_given",  piesGiven + 1);
					} else if (piesGiven == 3) {
						say(script, "I accidentally lost the pie");
						npcsay(script, "Lost it?!",
							"Look, I'm not stupid.",
							"I know what game you're playing.",
							"The pies are great, but if you've lost this many of them",
							"I really feel like you're just taking advantage of me"
							);
						say(script, "No... I lost it...");
						npcsay(script, "Look, this is your last one.");
						npcsay(script, "DO NOT LOSE IT.");
						give(script, ItemId.PUMPKIN_PIE.id(), 1);
						setvar(script, "pumpkin_pies_given",  piesGiven + 1);
					} else {
						say(script, "I accidentally lost the pie");
						npcsay(script, "No more freebies.");
						if (player.getCarriedItems().hasCatalogID(ItemId.EGG.id()) &&
							player.getCarriedItems().hasCatalogID(ItemId.MILK.id()) &&
							player.getCarriedItems().hasCatalogID(ItemId.PUMPKIN.id()) &&
							player.getCarriedItems().hasCatalogID(ItemId.PIE_SHELL.id())) {
							say(script, "But I have the ingredients to make another...");
							// The ingredients may be gone by the end of the line, a deliberate deviation (design §2, U179).
							if (!ifheld(script, ItemId.EGG.id(), 1) || !ifheld(script, ItemId.MILK.id(), 1)
								|| !ifheld(script, ItemId.PUMPKIN.id(), 1) || !ifheld(script, ItemId.PIE_SHELL.id(), 1)) return;
							if (player.getCarriedItems().remove(new Item(ItemId.EGG.id())) > -1
								&& player.getCarriedItems().remove(new Item(ItemId.MILK.id())) > -1
								&& player.getCarriedItems().remove(new Item(ItemId.PUMPKIN.id())) > -1
								&& player.getCarriedItems().remove(new Item(ItemId.PIE_SHELL.id())) > -1) {
									mes(script, "Aggie waves her hands about, and all the ingredients merge together");
									delay(script, 3);
									give(script, ItemId.PUMPKIN_PIE.id(), 1);
									npcsay(script, "Get out of my sight.");
									npcsay(script, "You're lucky you're not a frog right now.");
									setvar(script, "pumpkin_pies_given",  piesGiven + 1);
							}
						} else if (player.getCarriedItems().hasCatalogID(ItemId.POT_OF_FLOUR.id(), Optional.of(false))) {
							mes(script, "Aggie waves her hands near you, and you seem to have lost some flour");
							delay(script, 3);
							var _ = player.getCarriedItems().remove(new Item(ItemId.POT_OF_FLOUR.id()));
							npcsay(script, "Thankyou for your kind present of flour",
								"I am sure you never meant to insult me");
						} else {
							npcsay(script, "I told you not to lose another one");
							npcsay(script, "And you did.");
							mes(script, "Aggie seems to think a moment");
							delay(script, 3);
							npcsay(script, "If you bring me a Pumpkin, a pieshell, an egg, and a bucket of Milk",
								"I can maybe work something out.");
						}
					}
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.AGGIE.id();
	}
}
