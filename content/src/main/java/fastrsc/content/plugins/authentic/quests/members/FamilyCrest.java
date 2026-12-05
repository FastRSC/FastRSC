package fastrsc.content.plugins.authentic.quests.members;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.external.Gauntlets;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class FamilyCrest implements QuestInterface, TalkNpcTrigger,
	OpLocTrigger,
	OpBoundTrigger,
	UseNpcTrigger,
	KillNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.FAMILY_CREST;
	}

	@Override
	public String getQuestName() {
		return "Family crest (members)";
	}

	@Override
	public int getQuestPoints() {
		return Quest.FAMILY_CREST.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		final QuestReward reward = Quest.FAMILY_CREST.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			Functions.incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		Functions.incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		player.message("Well done you have completed the family crest quest");
	}

	/**
	 * NPCS: #309 - Dimintheis - quest starter #310 - Chef - 1st son in catherby
	 * #307 - man in alkharid #314 - wizard 3rd son.
	 */
	private static void dimintheisDialogue(Script script, Player player, Npc npc, int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(Quests.FAMILY_CREST)) {
				case 0:
					npcsay(script, "Hello, my name is Dimintheis",
						"Of the noble family of Fitzharmon");
					//do not send over
					int menu = multi(script, false,
						"Why would a nobleman live in a little hut like this?",
						"You're rich then?, can I have some money?",
						"Hi, I am bold adventurer");
					if (menu == 0) {
						say(script, "Why would a nobleman live in a little hut like this?");
						npcsay(script, "The king has taken my estate from me",
							"Until I can show him my family crest");
						int first = multi(script, "Why would he do that?",
							"So where is this crest?");
						if (first == 0) {
							dimintheisDialogue(script, player, npc, Dimintheis.TRADITION);
						} else if (first == 1) {
							dimintheisDialogue(script, player, npc, Dimintheis.THREE_SONS);
						}
					} else if (menu == 1) {
						say(script, "You're rich then?", "Can I have some money?");
						npcsay(script, "Lousy beggar",
							"There's to many of your sort about these days",
							"If I gave money to each of you who asked",
							"I'd be living on the streets myself");
					} else if (menu == 2) {
						say(script, "Hi, I am a bold adventurer");
						npcsay(script, "An adventurer hmm?",
							"I may have an adventure for you",
							"I desperatly need my family crest returning to me");
						int menu2 = multi(script, false, //do not send over
							"Why are you so desperate for it?",
							"So where is this crest?",
							"I'm not interested in that adventure right now");
						if (menu2 == 0) {
							say(script, "Why are you desperate for it?");
							dimintheisDialogue(script, player, npc, Dimintheis.TRADITION);
						} else if (menu2 == 1) {
							say(script, "so where is this crest?");
							dimintheisDialogue(script, player, npc, Dimintheis.THREE_SONS);
						} else if (menu2 == 2) {
							say(script, "I'm not interested in that adventure right now");
						}
					}
					break;
				case 1:
					say(script, "Where did you say I could find Caleb?");
					npcsay(script, "I heard word that my son Caleb is alive trying to earn his fortune",
						"As a great chef, far away in the lands beyond white wolf mountain");
					break;
				case 2:
				case 3:
				case 4:
				case 5:
				case 6:
				case 7:
				case 8:
					boolean gave_crest = false;
					if (ifheld(script, ItemId.FAMILY_CREST.id(), 1)) {
						say(script, "I have retrieved your crest");
						mes(script, "You give the crest to Dimintheis");
						delay(script, 3);
						// The crest may be gone by the end of the talk, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.FAMILY_CREST.id(), 1)) return;
						remove(script, ItemId.FAMILY_CREST.id(), 1);
						gave_crest = true;
					} else if (ifheld(script, ItemId.CREST_FRAGMENT_ONE.id(), 1)
						&& ifheld(script, ItemId.CREST_FRAGMENT_TWO.id(), 1)
						&& ifheld(script, ItemId.CREST_FRAGMENT_THREE.id(), 1)) {
						say(script, "I have retrieved your crest");
						mes(script, "You give the parts of the crest to Dimintheis");
						// The crest parts may be gone by the end of the talk, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.CREST_FRAGMENT_ONE.id(), 1) || !ifheld(script, ItemId.CREST_FRAGMENT_TWO.id(), 1) || !ifheld(script, ItemId.CREST_FRAGMENT_THREE.id(), 1)) return;
						remove(script, ItemId.CREST_FRAGMENT_ONE.id(), 1);
						remove(script, ItemId.CREST_FRAGMENT_TWO.id(), 1);
						remove(script, ItemId.CREST_FRAGMENT_THREE.id(), 1);
						gave_crest = true;
					}
					if (gave_crest) {
						player.getCache().remove("north_leverA");
						player.getCache().remove("south_lever");
						player.getCache().remove("north_leverB");
						npcsay(script, "Thankyou for your kindness",
							"I cannot express my gratitude enough",
							"You truly are a great hero");
						player.sendQuestComplete(script, Quests.FAMILY_CREST);
						npcsay(script, "How can I reward you I wonder?",
							"I suppose these gauntlets would make a good reward",
							"If you die you will always retain these gauntlets");
						mes(script, "Dimintheis gives you a pair of gauntlets");
						give(script, ItemId.STEEL_GAUNTLETS.id(), 1);
						player.getCache().set("famcrest_gauntlets", Gauntlets.STEEL.id());
						npcsay(script, "These gautlets can be granted extra powers",
							"Take them to one of my boys, they can each do something to them",
							"Though they can only receive one of the three powers");

						return;
					}
					npcsay(script,  "How are you doing finding the crest");
					say(script, "I don't have it yet");
					break;
				case -1:
					npcsay(script, "Thankyou for saving our family honour",
						"We will never forget you");
					if (Functions.config(script).CAN_RETRIEVE_POST_QUEST_ITEMS) {
						final int gauntletsId = Gauntlets.getById(getGauntletEnchantment(player)).catalogId();
						// Recover gauntlets without dying
						if (!ifheld(script, gauntletsId, 1)
							&& !ifworn(script, gauntletsId)
							&& !player.getBank().hasItemId(gauntletsId)) {
							if (multi(script, "You're welcome!", "I've lost my gauntlets") != 1) return;

							npcsay(script, "That's unfortunate",
								"However they are magically bound to you",
								"You can get them back by simply dying");

							if (multi(script, "Oh okay I'll go do that", "I don't want to die!") != 1) return;

							npcsay(script, "I guess that's fair enough",
								"Thankfully I know a bit of magic myself");
							mes(script, "Dimintheis produces your gauntlets and hands them to you");
							give(script, gauntletsId, 1);
							delay(script, 3);
							npcsay(script, "There you are",
								"I trust you'll take better care of them this time");
						} else {
							disenchantGauntlets(script, player, npc);
						}
					}
					break;
			}
		}
		switch (cID) {
			case Dimintheis.THREE_SONS:
				npcsay(script, "Well my 3 sons took it with them many years ago",
					"When they rode out to fight in the war",
					"Against the undead necromancer and his army",
					"I didn't hear from them for many years and mourned them dead",
					"However recently I heard word that my son Caleb is alive",
					"trying to earn his fortune",
					"As a great chef, far away in the lands beyond white wolf mountain");
				int menu3 = multi(script, false, //do not send over
					"Ok I will help you",
					"I'm not interested in that adventure right now");
				if (menu3 == 0) {
					say(script, "Ok, I will help you");
					npcsay(script, "I thank you greatly",
						"If you find Caleb send him my love");
					player.updateQuestStage(Quests.FAMILY_CREST, 1); // QUEST STARTED.
				} else if (menu3 == 1) {
					say(script, "I'm not interested in that adventure right now");
				}
				break;
			case Dimintheis.TRADITION:
				npcsay(script, "We have this tradition in the Varrocian arostocracy",
					"Each noble family has an ancient crest",
					"This represents the honour and lineage of the family",
					"If you are to lose this crest, the family's estate is given to the crown",
					"until the crest is returned",
					"In times past when there was much infighting between the various families",
					"Capturing a family's crest meant you captured their land");
				say(script, "so where is this crest?");
				dimintheisDialogue(script, player, npc, Dimintheis.THREE_SONS);
				break;
		}
	}

	public static void disenchantGauntlets(Script script, Player player, Npc npc) {
		int goldCost = 200000;
		int drunkDragons = 3;
		if (player.getCarriedItems().getInventory().hasCatalogID(Gauntlets.getById(getGauntletEnchantment(player)).catalogId())
		&& getGauntletEnchantment(player) != Gauntlets.STEEL.id()) {

			boolean hasBoughtDrinks = player.getCarriedItems().getInventory().countId(ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id(), Optional.of(false)) >= drunkDragons;
			boolean hasMadeDrinks = player.getCarriedItems().getInventory().countId(ItemId.DRUNK_DRAGON.id(), Optional.of(false)) >= drunkDragons;

			if ((hasBoughtDrinks || hasMadeDrinks)
				&& player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= goldCost) {

				if (multi(script, "You're welcome", "I've got your stuff, let's do this") == 1) {
					for (int i = 0; i < drunkDragons; i++) {
						mes(script, "You give a Drunk dragon to Dimintheis");
						delay(script, 3);
						// The drinks or coins may be gone by this pass, the drinks given come back, a deliberate deviation (design §2, U179).
						if (!Functions.ifheld(player, hasBoughtDrinks ? ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id() : ItemId.DRUNK_DRAGON.id(), drunkDragons - i) || !Functions.ifheld(player, ItemId.COINS.id(), goldCost)) {
							if (i > 0) give(script, hasBoughtDrinks ? ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id() : ItemId.DRUNK_DRAGON.id(), i);
							return;
						}
						if (hasBoughtDrinks) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id()));
						} else if (hasMadeDrinks) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.DRUNK_DRAGON.id()));
						}
					}
					mes(script, "You give " + goldCost + " coins to Dimintheis");
					delay(script, 3);
					// The coins may be gone by the end of the talk, the drinks given come back, a deliberate deviation (design §2, U179).
					if (!Functions.ifheld(player, ItemId.COINS.id(), goldCost)) {
						give(script, hasBoughtDrinks ? ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id() : ItemId.DRUNK_DRAGON.id(), drunkDragons);
						return;
					}
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), goldCost));
					mes(script, "You give your gauntlets to Dimintheis");
					delay(script, 3);
					Item itemToRemove = player.getCarriedItems().getEquipment().get(
						player.getCarriedItems().getEquipment().searchEquipmentForItem(
							Gauntlets.getById(getGauntletEnchantment(player)).catalogId()));
					if (itemToRemove == null) {
						itemToRemove = player.getCarriedItems().getInventory().get(
							player.getCarriedItems().getInventory().getLastIndexById(
								Gauntlets.getById(getGauntletEnchantment(player)).catalogId(), Optional.of(false)));
					}
					// The gauntlets may be gone by the end of the talk, the drinks and coins given come back, a deliberate deviation (design §2, U179).
					if (itemToRemove == null) {
						give(script, hasBoughtDrinks ? ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id() : ItemId.DRUNK_DRAGON.id(), drunkDragons);
						give(script, ItemId.COINS.id(), goldCost);
						return;
					}
					var _ = player.getCarriedItems().remove(itemToRemove);
					mes(script, "Dimintheis takes your gauntlets");
					delay(script, 3);
					mes(script, "He mutters some words that you don't understand");
					delay(script, 3);
					mes(script, "He hands you back a pair of steel gauntlets");
					delay(script, 3);
					give(script, Gauntlets.STEEL.catalogId(), 1);
					player.getCache().set("famcrest_gauntlets", Gauntlets.STEEL.id());
					npcsay(script, "It's done",
						"Just don't tell my kids about this");
				}

			} else {
				if (multi(script, "You're welcome", "I may have made an error in judgement...") == 1) {
					npcsay(script, "How so?");
					int choice = multi(script, "I should have sided with the demon",
						"While I love my enchanted gauntlets, I would like a different enchantment");
					if (choice == 0) {
						npcsay(script, "Bit late for that now...");
					} else if (choice == 1) {
						npcsay(script, "Alright I can disenchant your gauntlets",
							"If you do me a favor");
						say(script, "I'm all ears");
						npcsay(script, "I'm going to need " + drunkDragons + " Drunk dragons and " + goldCost + " coins");
						choice = multi(script, "Sure no problem",
							"No way",
							"How am I supposed to get a dragon drunk?");
						if (choice == 2) {
							npcsay(script, "You don't",
								"It's a fancy-schmancy cocktail made by the little folk that live in trees");
							multi(script, "Sure I can do that",
								"That seems like too much effort, I'll pass");
						}
					}
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.DIMINTHEIS.id() || npc.getID() == NpcId.AVAN.id() || npc.getID() == NpcId.JOHNATHON.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (!player.getWorld().getServer().getConfig().MEMBER_WORLD) {
			freePlayerDialogue(script, player, npc);
			return;
		}
		if (npc.getID() == NpcId.DIMINTHEIS.id()) {
			dimintheisDialogue(script, player, npc, -1);
		}
		else if (npc.getID() == NpcId.AVAN.id()) {
			switch (player.getQuestStage(this)) {
				case -1:
					npcsay(script, "I have heard word from my father",
						"Thankyou for helping to restore our family honour");
					if (player.getCarriedItems().hasCatalogID(ItemId.STEEL_GAUNTLETS.id(), Optional.of(false))
						&& getGauntletEnchantment(player) == Gauntlets.STEEL.id()) {
						say(script, "Your father said that you could improve these Gauntlets in some way for me");
						npcsay(script, "Indeed I can",
							"In my quest to find the perfect gold I learned a lot",
							"I can make it so when you're wearing these");
						npcsay(script, "You gain more experience when smithing gold");
						int menu = multi(script, false, //do not send over
							"That sounds good, improve them for me",
							"I think I'll check my other options with your brothers");
						if (menu == 0) {
							say(script, "That sounds good, enchant them for me");
							mes(script, "Avan takes out a little hammer");
							delay(script, 3);
							mes(script, "He starts pounding on the gauntlets");
							delay(script, 3);
							mes(script, "Avan hands the gauntlets to you");
							delay(script, 3);
							Item itemToRemove = player.getCarriedItems().getEquipment().get(
								player.getCarriedItems().getEquipment().searchEquipmentForItem(
									ItemId.STEEL_GAUNTLETS.id()));
							if (itemToRemove == null) {
								itemToRemove = player.getCarriedItems().getInventory().get(
									player.getCarriedItems().getInventory().getLastIndexById(
										ItemId.STEEL_GAUNTLETS.id(), Optional.of(false)));
							}
							if (itemToRemove == null) return;
							var _ = player.getCarriedItems().remove(itemToRemove);
							var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.GAUNTLETS_OF_GOLDSMITHING.id()));
							player.getCache().set("famcrest_gauntlets", Gauntlets.GOLDSMITHING.id());
						} else if (menu == 1) {
							say(script, "I think I'll check my other options with your brothers");
							npcsay(script, "Ok if you insist on getting help from the likes of them");
						}
					}
					break;
				case 0:
				case 1:
				case 2:
				case 3:
					npcsay(script, "Can't you see I'm busy?");
					break;
				case 4:
					int menu = multi(script, false, //do not send over
						"Why are you hanging around in a scorpion pit?",
						"I'm looking for a man named Avan");
					if (menu == 0) {
						say(script, "Why are you hanging about in a scorpion pit?");
						npcsay(script, "It's a good place to find gold");
					} else if (menu == 1) {
						say(script, "I'm looking for a man named Avan");
						npcsay(script, "I'm called Avan yes");
						say(script, "You have part of a crest",
							"I have been sent to fetch it");
						npcsay(script, "Is one of my good for nothing brothers after it again?");
						say(script, "no your father would like it back");
						npcsay(script, "Oh Dad wants it this time",
							"Well I'll tell you what I'll do",
							"I'm trying to obtain the perfect jewellry",
							"There is a lady I am trying to impress",
							"What I want is a gold ring with a red stone in",
							"And a necklace to match",
							"Not just any gold mind you",
							"The gold in these rocks doesn't seem to be of the best quality",
							"I want as good a quality as you can get");
						say(script, "Any ideas where I can find that?");
						npcsay(script, "Well I have been looking for such gold for a while",
							"My latest lead was a dwarf named Boot",
							"Though he has gone back to his home in the mountain now");
						say(script, "Ok I will try to get what you are after");
						player.updateQuestStage(this, 5);
					}
					break;
				case 5:
					npcsay(script, "So how are you doing getting the jewellry?");
					say(script, "I'm still after that perfect gold");
					npcsay(script, "Well I have been looking for such gold for a while",
						"My latest lead was a dwarf named Boot",
						"Though he has gone back to his home in the mountain now");
					break;
				case 6:
					npcsay(script, "So how are you doing getting the jewellry?");
					if (player.getCarriedItems().hasCatalogID(ItemId.RUBY_RING_FAMILYCREST.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.RUBY_NECKLACE_FAMILYCREST.id(), Optional.of(false))) {
						say(script, "I have it");
						npcsay(script, "These are brilliant");
						player.message("You exchange the jewellry for a piece of crest");
						// The jewellery may be gone by the end of the talk, a deliberate deviation (design §2, U179).
						if (!Functions.ifheld(player, ItemId.RUBY_RING_FAMILYCREST.id(), 1) || !Functions.ifheld(player, ItemId.RUBY_NECKLACE_FAMILYCREST.id(), 1)) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.RUBY_RING_FAMILYCREST.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.RUBY_NECKLACE_FAMILYCREST.id()));
						give(script, ItemId.CREST_FRAGMENT_TWO.id(), 1);
						npcsay(script, "These are a fine piece of work",
							"Such marvelous gold to",
							"I suppose you will be after the last piece of crest now",
							"I heard my brother Johnathon is now a young mage",
							"He is hunting some demon in the wilderness",
							"But he's not doing a very good job of it",
							"He spends most his time recovering in an inn",
							"on the edge of the wilderness");
						player.updateQuestStage(this, 7);
					} else {
						say(script, "I have spoken to boot about the perfect gold",
							"I haven't bought you your jewellry yet though");
						npcsay(script, "Remember I want a gold ring with a red stone in",
							"And a necklace to match");
					}
					break;
				case 7:
					say(script, "Where did you say I could find Johnathon again?");
					npcsay(script, "I heard my brother Johnathon is now a young mage",
						"He is hunting some demon in the wilderness",
						"But he's not doing a very good job of it",
						"He spends most his time recovering in an inn",
						"on the edge of the wilderness");
					break;
				case 8:
					npcsay(script, "How are you doing getting the rest of the crest?");
					if (player.getCarriedItems().hasCatalogID(ItemId.FAMILY_CREST.id(), Optional.of(false))) {
						say(script, "I have found it");
						npcsay(script, "Well done, take it to my father");
					} else if (!player.getCarriedItems().hasCatalogID(ItemId.CREST_FRAGMENT_TWO.id(), Optional.of(false))) {
						int menu2 = multi(script, "I am still working on it",
							"I have lost the piece you gave me");
						if (menu2 == 0) {
							npcsay(script, "Well good luck in your quest");
						} else if (menu2 == 1) {
							npcsay(script, "Ah well here is another one");
							give(script, ItemId.CREST_FRAGMENT_TWO.id(), 1);
						}
					} else {
						say(script, "I am still working on it");
						npcsay(script, "Well good luck in your quest");
					}
					break;
			}
		}
		else if (npc.getID() == NpcId.JOHNATHON.id()) {
			if (player.getQuestStage(this) >= 0 && player.getQuestStage(this) < 7) {
				npcsay(script, "I am so very tired, leave me to rest");
			} else if (player.getQuestStage(this) == 7) {
				if (player.getCache().hasKey("johnathon_ill")) {
					npcsay(script, "Arrgh what has that spider done to me",
						"I feel so ill, I can hardly think");
					return;
				}
				say(script, "Greetings, are you Johnathon Fitzharmon?");
				npcsay(script, "That is I");
				say(script, "I seek your fragment of the Fitzharmon family quest");
				npcsay(script, "The poison it is too much",
					"arrgh my head is all of a spin");
				player.message("Sweat is pouring down Johnathon's face");
				player.getCache().store("johnathon_ill", true);
			} else if (player.getQuestStage(this) == 8) {
				if (player.getCarriedItems().hasCatalogID(ItemId.CREST_FRAGMENT_THREE.id(), Optional.of(false))) {
					say(script, "I have your part of the crest now");
					npcsay(script, "Well done take it to my father");
					return;
				}
				npcsay(script, "I'm trying to kill the demon chronozon  that you mentioned");
				int menu = multi(script, "So is this Chronozon hard to defeat?",
					"Where can I find Chronozon?", "Wish me luck");
				if (menu == 0) {
					DEFEAT(script, player, npc);
				} else if (menu == 1) {
					FIND(script, player, npc);
				} else if (menu == 2) {
					npcsay(script, "Good luck");
				}
			} else if (player.getQuestStage(this) == -1) {
				npcsay(script, "Hello again");
				if (player.getCarriedItems().hasCatalogID(ItemId.STEEL_GAUNTLETS.id(), Optional.of(false)) && getGauntletEnchantment(player) == Gauntlets.STEEL.id()) {
					say(script, "Your father tells me, you can improve these gauntlets a bit");
					npcsay(script, "He would be right",
						"Though I didn't get good enough at the death spells to defeat chronozon",
						"I am pretty good at the chaos spells",
						"I can enchant your gauntlets so that your bolt spells are more effective");
					int menu = multi(script, "That sounds good to me",
						"I shall see what options your brothers can offer me first");
					if (menu == 0) {
						mes(script, "Johnathon waves his staff");
						delay(script, 3);
						mes(script, "The gauntlets sparkle and shimmer");
						delay(script, 3);
						Item itemToRemove = player.getCarriedItems().getEquipment().get(
							player.getCarriedItems().getEquipment().searchEquipmentForItem(
								ItemId.STEEL_GAUNTLETS.id()));
						if (itemToRemove == null) {
							itemToRemove = player.getCarriedItems().getInventory().get(
								player.getCarriedItems().getInventory().getLastIndexById(
									ItemId.STEEL_GAUNTLETS.id(), Optional.of(false)));
						}
						if (itemToRemove == null) return;
						var _ = player.getCarriedItems().remove(itemToRemove);
						var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.GAUNTLETS_OF_CHAOS.id()));
						player.getCache().set("famcrest_gauntlets", Gauntlets.CHAOS.id());
					} else if (menu == 0) {
						npcsay(script, "Boring crafting and cooking enhacements knowing them");
					}
				} else {
					npcsay(script, "My family now considers you a hero");
				}
			}
		}
	}

	// All recreated/reconstructed
	private void freePlayerDialogue(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.DIMINTHEIS.id()) {
			npcsay(script, "Hello traveller, can't talk now",
				"maybe you can come back later");
		} else if (npc.getID() == NpcId.JOHNATHON.id()) {
			npcsay(script, "I am so very tired, leave me to rest");
		} else if (npc.getID() == NpcId.AVAN.id()) {
			npcsay(script, "Can't you see I'm busy?");
		}
	}

	public static int getGauntletEnchantment(Player player) {
		try {
			return player.getCache().getInt("famcrest_gauntlets");
		} catch (Exception e) {
			return Gauntlets.STEEL.id();
		}
	}

	/**
	 * DOORS: #91 - front door #88 - south left door #90 - south right door #92
	 * - north door
	 * <p>
	 * p.message("The door is locked"); p.message("The door swings open");
	 * p.message("You go through the door");
	 **/

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return (obj.getID() == 88 && obj.getX() == 509 && obj.getY() == 3441) || (obj.getID() == 90 && obj.getX() == 512 && obj.getY() == 3441)
				|| obj.getID() == 91 || obj.getID() == 92;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		switch (obj.getID()) {
			case 88:
				if (player.getCache().hasKey("north_leverA")
					&& player.getCache().hasKey("south_lever")
					&& player.getCache().getBoolean("north_leverA")
					&& player.getCache().getBoolean("south_lever")) {
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);
				} else if (player.getCache().hasKey("north_leverA")
					&& player.getCache().hasKey("north_leverB")
					&& player.getCache().hasKey("south_lever")
					&& player.getCache().getBoolean("north_leverA")
					&& player.getCache().getBoolean("north_leverB")
					&& player.getCache().getBoolean("south_lever")) {
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);

				} else {
					player.message("The door is locked");
				}
				break;
			case 90:
				if (player.getCache().hasKey("north_leverA")
					&& player.getCache().hasKey("south_lever")
					&& player.getCache().getBoolean("north_leverA")
					&& !player.getCache().getBoolean("south_lever")) {
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);
				} else if (
					player.getCache().hasKey("north_leverA")
						&& player.getCache().hasKey("north_leverB")
						&& player.getCache().hasKey("south_lever")
						&& player.getCache().getBoolean("north_leverA")
						&& player.getCache().getBoolean("north_leverB")
						&& !player.getCache().getBoolean("south_lever")) {
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);
				} else {
					player.message("The door is locked");
				}
				break;
			case 91:
				if (player.getCache().hasKey("north_leverA")
					&& player.getCache().hasKey("north_leverB")
					&& player.getCache().hasKey("south_lever")
					&& player.getCache().getBoolean("north_leverA")
					&& player.getCache().getBoolean("north_leverB")
					&& !player.getCache().getBoolean("south_lever")) {
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);
				} else if (player.getQuestStage(this) == -1) { // FREE ACCESS TO THE
					// HELLHOUND ROOM AFTER
					// COMPLETING QUEST
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);
				} else {
					player.message("The door is locked");
				}
				break;
			case 92:
				if (player.getCache().hasKey("north_leverA")
					&& (player.getCache().hasKey("north_leverB")
					|| player.getCache().hasKey("south_lever"))
					&& !player.getCache().getBoolean("north_leverA")
					&& (player.getCache().getBoolean("south_lever") || player.getCache()
					.getBoolean("north_leverB"))) {
					player.message("The door swings open");
					player.message("You go through the door");
					Functions.doDoor(obj, player);
				} else {
					player.message("The door is locked");
				}
				break;
		}
	}

	/**
	 * LEVERS: #316 - north lever infront of door #318 - north lever inside door
	 * #317 - south lever inside door
	 * <p>
	 * p.message("You pull the lever down"); p.message("you hear a clunk");
	 **/

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 316 || obj.getID() == 317 || obj.getID() == 318;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (command.equalsIgnoreCase("pull") && (obj.getID() == 316 || obj.getID() == 317 || obj.getID() == 318))
			doLever(player, obj.getID());
		else if (command.equalsIgnoreCase("inspect") && (obj.getID() == 316 || obj.getID() == 317 || obj.getID() == 318))
			inspectLever(player, obj.getID());
	}

	public void inspectLever(Player player, int objectID) {
		if (player.getQuestStage(Quests.FAMILY_CREST) == -1) {
			player.message("nothing interesting happens"); // SAID SO ON WIKI.
			return;
		}
		String leverName = null;
		if (objectID == 316) {
			leverName = "north_leverA";
		} else if (objectID == 317) {
			leverName = "south_lever";
		} else if (objectID == 318) {
			leverName = "north_leverB";
		}
		player.message("The lever is "
			+ (player.getCache().hasKey(leverName) && player.getCache().getBoolean(leverName) ? "down" : "up"));
	}

	public void doLever(Player player, int objectID) {
		if (player.getQuestStage(Quests.FAMILY_CREST) == -1) {
			player.message("nothing interesting happens"); // SAID SO ON WIKI.
			return;
		}
		if (!player.getCache().hasKey("north_leverA")) {
			player.getCache().store("north_leverA", false);
			player.getCache().store("south_lever", false);
			player.getCache().store("north_leverB", false);
		}
		String leverName = null;
		if (objectID == 316) {
			leverName = "north_leverA";
		} else if (objectID == 317) {
			leverName = "south_lever";
		} else if (objectID == 318) {
			leverName = "north_leverB";
		}
		player.getCache().store(leverName, !player.getCache().getBoolean(leverName));
		player.message("You pull the lever "
			+ (player.getCache().getBoolean(leverName) ? "down" : "up"));
		player.message("you hear a clunk");
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.JOHNATHON.id() && !item.getNoted() &&
			DataConversions.inArray(new int[]{ItemId.FULL_CURE_POISON_POTION.id(), ItemId.TWO_CURE_POISON_POTION.id(),
				ItemId.ONE_CURE_POISON_POTION.id()}, item.getCatalogId());
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (npc.getID() == NpcId.JOHNATHON.id() && !item.getNoted() &&
			DataConversions.inArray(new int[]{ItemId.FULL_CURE_POISON_POTION.id(), ItemId.TWO_CURE_POISON_POTION.id(),
				ItemId.ONE_CURE_POISON_POTION.id()}, item.getCatalogId())) {
			if (player.getQuestStage(this) == 7) {
				mes(script, "You feed your potion to Johnathon");
				delay(script, 3);
				// The potion may be gone by the end of the wait, a deliberate deviation (design §2, U182).
				if (player.getCarriedItems().remove(new Item(item.getCatalogId())) == -1) return;
				player.updateQuestStage(this, 8);
				if (player.getCache().hasKey("johnathon_ill")) {
					player.getCache().remove("johnathon_ill");
				}
				npcsay(script, "Wow I'm feeling a lot better now",
					"Thankyou, what can I do for you?");
				say(script, "I'm after your part of the fitzharmon family crest");
				npcsay(script, "Ooh I don't think I have that anymore",
					"I have been trying to slay chronozon the blood demon",
					"and I think I dropped a lot of my things near him when he drove me away",
					"He will have it now");
				int menu = multi(script, "So is this Chronozon hard to defeat?",
					"Where can I find Chronozon?",
					"So how did you end up getting poisoned");
				if (menu == 0) {
					DEFEAT(script, player, npc);
				} else if (menu == 1) {
					FIND(script, player, npc);
				} else if (menu == 2) {
					POISONED(script, player, npc);
				}
			} else {
				player.message("nothing interesting happens");
			}
		}
	}

	private void DEFEAT(Script script, Player player, Npc n) {
		npcsay(script, "Well you will need to be a good mage",
			"And I don't seem to be able to manage it",
			"He will need to be hit by the 4 elemental spells of death",
			"Before he can be defeated");
		int menu = multi(script, "Where can I find Chronozon?",
			"So how did you end up getting poisoned",
			"I will be on my way now");
		if (menu == 0) {
			FIND(script, player, n);
		} else if (menu == 1) {
			POISONED(script, player, n);
		}
	}

	private void POISONED(Script script, Player player, Npc n) {
		npcsay(script, "There are spiders towards the entrance to Chronozon's cave",
			"I must have taken a nip from one of them");
		int menu2 = multi(script, "So is this Chronozon hard to defeat?",
			"Where can I find Chronozon?", "I will be on my way now");
		if (menu2 == 0) {
			DEFEAT(script, player, n);
		} else if (menu2 == 1) {
			FIND(script, player, n);
		}
	}

	private void FIND(Script script, Player player, Npc n) {
		npcsay(script, "He is in the wilderness, somewhere below the obelisk of air");
		int menu = multi(script, "So is this Chronozon hard to defeat?",
			"So how did you end up getting poisoned",
			"I will be on my way now");
		if (menu == 0) {
			DEFEAT(script, player, n);
		} else if (menu == 1) {
			POISONED(script, player, n);
		}
	}

	@Override
	public boolean blockKillNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.CHRONOZON.id();
	}

	/**
	 * LAST FIGHT MESSAGES p.message("chronozon weakens");
	 * p.message("Chronozon regenerates"); FINALLY IF ALL SPELLS CASTED HE DIES
	 * AND DROP LAST CREST PIECE: ID: 697 (ONLY DROPPING IF QUEST STAGE 8)
	 */

	@Override
	public void onKillNpc(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.CHRONOZON.id()) {
			String[] elementals = new String[]{"wind", "water", "earth",
				"fire"};
			boolean regenerate = false;
			for (String s : elementals) {
				if (!player.getAttribute("chronoz_" + s, false)) {
					regenerate = true;
					break;
				}
			}
			if (regenerate) {
				npc.getSkills().setLevel(Skill.HITS.id(), npc.getDef().hits);
				player.message("Chronozon regenerates");
				npc.killed = false;
			} else {
				player.getWorld().registerItem(
					new GroundItem(player.getWorld(), ItemId.ASHES.id(), npc.getX(), npc.getY(), 1, player));
				if (player.getQuestStage(this) == 8) {
					player.getWorld().registerItem(
						new GroundItem(player.getWorld(), ItemId.CREST_FRAGMENT_THREE.id(), npc.getX(), npc.getY(), 1, player));
				}
				npc.remove();
			}
		}

	}

	class Dimintheis {
		public static final int THREE_SONS = 0;
		public static final int TRADITION = 1;
	}

}
