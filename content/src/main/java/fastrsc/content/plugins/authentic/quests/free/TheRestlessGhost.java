package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class TheRestlessGhost implements QuestInterface, TakeObjTrigger,
	TalkNpcTrigger, OpLocTrigger,
	UseLocTrigger {

	private static final int GHOST_COFFIN_OPEN = 40;
	private static final int GHOST_COFFIN_CLOSED = 39;

	@Override
	public int getQuestId() {
		return Quests.THE_RESTLESS_GHOST;
	}

	@Override
	public String getQuestName() {
		return "The restless ghost";
	}

	@Override
	public int getQuestPoints() {
		return Quest.THE_RESTLESS_GHOST.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		if (player.getConfig().INFLUENCE_INSTEAD_QP) {
			player.message("You have completed the ghost quest");
		} else {
			player.message("You have completed the restless ghost quest");
		}
		final QuestReward reward = Quest.THE_RESTLESS_GHOST.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	private void ghostDialogue(Script script, Player player, Npc n, int cID) {
		if (n.getID() == NpcId.GHOST_RESTLESS.id()) {
			if (player.getQuestStage(this) == -1) {
				player.message("The ghost doesn't appear interested in talking");
				return;
			}
			if (cID == -1) {
				if (player.getQuestStage(this) == 3) {
					say(script, player, n, "Hello ghost, how are you?");
					npcsay(script, player, n, "How are you doing finding my skull?");
					if (!player.getCarriedItems().hasCatalogID(ItemId.QUEST_SKULL.id(), Optional.of(false))) {
						say(script, player, n, "Sorry, I can't find it at the moment");
						npcsay(script, player,
							n,
							"Ah well keep on looking",
							"I'm pretty sure it's somewhere in the tower south west from here",
							"There's a lot of levels to the tower, though",
							"I suppose it might take a little while to find");
						// kosher: this condition made player need to restart skull process incl. skeleton fight
						player.getCache().remove("tried_grab_skull");
					} else {
						say(script, player, n, "I have found it");
						npcsay(script, player,
							n,
							"Hurrah now I can stop being a ghost",
							"You just need to put it in my coffin over there",
							"And I will be free");
					}
					return;
				}
				if (player.getQuestStage(this) == 0
					|| !player.getCarriedItems().getEquipment().hasEquipped(ItemId.AMULET_OF_GHOSTSPEAK.id())) {
					say(script, player, n, "Hello ghost, how are you?");
					npcsay(script, player, n, "Wooo wooo wooooo");
					int choice = multi(script, player, n,
						"Sorry I don't speak ghost",
						"Ooh that's interesting",
						"Any hints where I can find some treasure?");
					if (choice == 0) {
						ghostDialogue(script, player, n, Ghost.DONTSPEAK);
					} else if (choice == 1) {
						npcsay(script, player, n, "Woo wooo", "Woooooooooooooooooo");
						int choice2 = multi(script, player, n,
							"Did he really?", "Yeah that's what I thought");
						if (choice2 == 0) {
							npcsay(script, player, n, "Woo");
							int choice3 = multi(script, player, n,
								"My brother had exactly the same problem",
								"Goodbye. Thanks for the chat");
							if (choice3 == 0) {
								npcsay(script, player, n, "Woo Wooooo",
									"Wooooo Woo woo woo");
								int choice4 = multi(
								script, 	player,
									n,
									"Goodbye. Thanks for the chat",
									"You'll have to give me the recipe some time");
								if (choice4 == 0) {
									ghostDialogue(script, player, n, Ghost.GOODBYE);
								} else if (choice4 == 1) {
									npcsay(script, player, n, "Wooooooo woo woooooooo");
									int choice6 = multi(script, player, n,
										"Goodbye. Thanks for the chat",
										"Hmm I'm not sure about that");
									if (choice6 == 0) {
										ghostDialogue(script, player, n, Ghost.GOODBYE);
									} else if (choice6 == 1) {
										ghostDialogue(script, player, n, Ghost.NOTSURE);
									}
								}
							} else if (choice3 == 1) {
								npcsay(script, player, n, "Wooo wooo",
									"Wooo woooooooooooooooo");
								int choice7 = multi(script, player, n,
									"Goodbye. Thanks for the chat",
									"Hmm I'm not sure about that");
								if (choice7 == 0) {
									ghostDialogue(script, player, n, Ghost.GOODBYE);
								} else if (choice7 == 1) {
									ghostDialogue(script, player, n, Ghost.NOTSURE);
								}
							}
						} else if (choice2 == 1) {
							npcsay(script, player, n, "Wooo woooooooooooooo");
							int choice5 = multi(script, player, n,
								"Goodbye. Thanks for the chat",
								"Hmm I'm not sure about that");
							if (choice5 == 0) {
								ghostDialogue(script, player, n, Ghost.GOODBYE);
							} else if (choice5 == 1) {
								ghostDialogue(script, player, n, Ghost.NOTSURE);
							}
						}
					} else if (choice == 2) {
						npcsay(script, player, n, "Wooooooo woo!");
						int choice8 = multi(script, player, n, false, //do not send over
							"Sorry I don't speak ghost",
							"Thank you. You've been very helpful");
						if (choice8 == 0) {
							say(script, player, n, "Sorry I don't speak ghost");
							ghostDialogue(script, player, n, Ghost.DONTSPEAK);
						} else if (choice8 == 1) {
							say(script, player, n, "Thank you. You've been very helpfull");
							npcsay(script, player, n, "Wooooooo");
						}
					}
				} else {
					say(script, player, n, "Hello ghost, how are you?");
					npcsay(script, player, n, "Not very good actually");
					say(script, player, n, "What's the problem then?");
					npcsay(script, player, n, "Did you just understand what I said?");
					int choice = multi(script, player, n, false, //do not send over
						"Yep, now tell me what the problem is",
						"No, you sound like you're speaking nonsense to me",
						"Wow, this amulet works");
					if (choice == 0) {
						say(script, player, n, "Yep, now tell me what the problem is");
						npcsay(script, player, n,
							"Wow this is incredible, I didn't expect any one to understand me again");
						say(script, player, n, "Yes, yes I can understand you",
							"But have you any idea why you're doomed to be a ghost?");
						npcsay(script, player, n, "I'm not sure");
						say(
						script, 	player,
							n,
							"I've been told a certain task may need to be completed",
							"So you can rest in peace");
						npcsay(script, player, n, "I should think it is probably because ",
							"A warlock has come along and stolen my skull",
							"If you look inside my coffin there",
							"you'll find my corpse without a head on it");
						say(script, player, n,
							"Do you know where this warlock might be now?");
						npcsay(script, player,
							n,
							"I think it was one of the warlocks who lives in the big tower",
							"In the sea southwest from here");
						say(script, player, n,
							"Ok I will try and get the skull back for you, so you can rest in peace.");
						npcsay(script, player,
							n,
							"Ooh thank you. That would be such a great relief",
							"It is so dull being a ghost");
						player.updateQuestStage(Quests.THE_RESTLESS_GHOST, 3);
					} else if (choice == 1) {
						say(script, player, n, "No");
						npcsay(script, player, n,
							"Oh that's a pity. You got my hopes up there");
						say(script, player, n, "Yeah, it is pity. Sorry");
						npcsay(script, player, n, "Hang on a second. You can understand me");
						int choice2 = multi(script, player, n, "No I can't", "Yep clever aren't I");
						if (choice2 == 0) {
							npcsay(script, player, n,
								"I don't know, the first person I can speak to in ages is a moron");
						} else if (choice2 == 1) {
							npcsay(script, player, n, "I'm impressed",
								"You must be very powerfull",
								"I don't suppose you can stop me being a ghost?");
							int choice3 = multi(script, player, n, false, //do not send over
								"Yes, Ok. Do you know why you're a ghost?",
								"No, you're scary");
							if (choice3 == 0) {
								say(script, player, n, "Yes, Ok do you know why you're a ghost?");
								ghostDialogue(script, player, n, Ghost.WHY);
							} else if (choice3 == 1) {
								say(script, player, n, "No, you're scary");
								ghostDialogue(script, player, n, Ghost.SCARY);
							}
						}
					} else if (choice == 2) {
						say(script, player, n, "Wow, this amulet works");
						npcsay(script, player,
							n,
							"Oh its your amulet that's doing it. I did wonder",
							"I don't suppose you can help me? I don't like being a ghost");
						int choice3 = multi(script, player, n, false, //do not send over
							"Yes, Ok. Do you know why you're a ghost?",
							"No, you're scary");
						if (choice3 == 0) {
							say(script, player, n, "Yes, Ok do you know why you're a ghost?");
							ghostDialogue(script, player, n, Ghost.WHY);
						} else if (choice3 == 1) {
							say(script, player, n, "No, you're scary");
							ghostDialogue(script, player, n, Ghost.SCARY);
						}
					}
				}
				return;
			}
			switch (cID) {
				case Ghost.DONTSPEAK:
					npcsay(script, player, n, "Woo woo?");
					say(script, player, n, "Nope still don't understand you");
					npcsay(script, player, n, "Woooooooo");
					say(script, player, n, "Never mind");
					break;
				case Ghost.GOODBYE:
					npcsay(script, player, n, "Wooo wooo");
					break;
				case Ghost.NOTSURE:
					npcsay(script, player, n, "Wooo woo");
					say(script, player, n, "Well if you insist");
					npcsay(script, player, n, "Wooooooooo");
					say(script, player, n, "Ah well, better be off now");
					npcsay(script, player, n, "Woo");
					say(script, player, n, "Bye");
					break;
				case Ghost.WHY:
					npcsay(script, player, n,
						"No, I just know I can't do anything much like this");
					say(
					script, 	player,
						n,
						"I've been told a certain task may need to be completed",
						"So you can rest in peace");
					npcsay(script, player, n, "I should think it is probably because ",
						"a warlock has come along and stolen my skull",
						"If you look inside my coffin there",
						"you'll find my corpse without a head on it");
					say(script, player, n, "Do you know where this warlock might be now?");
					npcsay(script, player,
						n,
						"I think it was one of the warlocks who lives in the big tower",
						"In the sea southwest from here");
					say(script, player, n,
						"Ok I will try and get the skull back for you, so you can rest in peace.");
					npcsay(script, player, n,
						"Ooh thank you. That would be such a great relief",
						"It is so dull being a ghost");
					player.updateQuestStage(Quests.THE_RESTLESS_GHOST, 3);
					break;
				case Ghost.SCARY:
					break;
			}
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (n.getID() == NpcId.GHOST_RESTLESS.id()) {
			ghostDialogue(script, player, n, -1);
		}
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == GHOST_COFFIN_OPEN || obj.getID() == GHOST_COFFIN_CLOSED) {
			if (command.equalsIgnoreCase("open")) {
				openGenericObject(obj, player, GHOST_COFFIN_OPEN, "You open the coffin");
			} else if (command.equalsIgnoreCase("close")) {
				closeGenericObject(obj, player, GHOST_COFFIN_CLOSED, "You close the coffin");
			} else {
				if (obj.getX() == 975 && player.getConfig().DEATH_ISLAND) {
					player.message("There's a small pillow and a book inside");
					delay(script, 3);
					player.message("The book's title is \"Basics of Caring for Livestock\"");
					return;
				}
				if (obj.getX() == 116 && config(script).MICE_TO_MEET_YOU_EVENT) {
					player.message("There's a small pillow and a book inside");
					delay(script, 3);
					player.message("The book's title is \"Basics of Saving and Investing\"");
					return;
				}
				if (player.getQuestStage(this) > 0) {
					player.message("There's a skeleton without a skull in here");
				} else if (player.getQuestStage(this) == -1) {
					player.message("Theres a nice and complete skeleton in here!");
				} else {
					player.message("You search the coffin and find some human remains");
				}
			}
		}
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == GHOST_COFFIN_OPEN && player.getQuestStage(this) == 3
			&& item.getCatalogId() == ItemId.QUEST_SKULL.id()) {
			mes(script, "You put the skull in the coffin");
			delay(script, 3);
			// The skull may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.QUEST_SKULL.id())) == -1) return;
			//on completion cache key no longer needed
			player.getCache().remove("tried_grab_skull");
			Npc npc = ifnearvisnpc(script, player, NpcId.GHOST_RESTLESS.id(), 8);
			if (npc != null) {
				npc.remove();
			}
			mes(script, "The ghost has vanished");
			delay(script, 3);
			mes(script, "You think you hear a faint voice in the air");
			delay(script, 3);
			mes(script, "Thank you");
			delay(script, 3);
			player.sendQuestComplete(script, Quests.THE_RESTLESS_GHOST);
			return;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GHOST_RESTLESS.id();
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return item.getCatalogId() == ItemId.QUEST_SKULL.id() && obj.getID() == GHOST_COFFIN_OPEN;
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == GHOST_COFFIN_OPEN || obj.getID() == GHOST_COFFIN_CLOSED;
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return i.getID() == ItemId.QUEST_SKULL.id();
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		if (i.getID() == ItemId.QUEST_SKULL.id()) {
			// spawn-place
			if (i.getX() == 218 && i.getY() == 3521) {
				if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) != 3) {
					say(script, player, null, "That skull is scary", "I've got no reason to take it", "I think I'll leave it alone");
					return;
				} else if (!player.getCache().hasKey("tried_grab_skull")) {
					player.getCache().store("tried_grab_skull", true);
					player.getWorld().unregisterItem(i);
					give(player, ItemId.QUEST_SKULL.id(), 1);
					Npc skeleton = ifnearvisnpc(script, player, NpcId.SKELETON_RESTLESS.id(), 10);
					if (skeleton == null) {
						//spawn skeleton and give message
						player.message("Out of nowhere a skeleton appears");
						skeleton = addnpc(player.getWorld(), NpcId.SKELETON_RESTLESS.id(), 216, 3520);
						skeleton.setShouldRespawn(false);
						skeleton.setChasing(player);
					} else {
						skeleton.setChasing(player);
					}

				}
				// allow if player had at least one time tried grab skull
				else {
					player.getWorld().unregisterItem(i);
					give(player, ItemId.QUEST_SKULL.id(), 1);
				}

			} else {
				say(script, player, null, "That skull is scary", "I've got no reason to take it", "I think I'll leave it alone");
				return;
			}
		}
	}

	class Ghost {
		public static final int DONTSPEAK = 0;
		public static final int GOODBYE = 1;
		public static final int NOTSURE = 2;
		public static final int WHY = 3;
		public static final int SCARY = 4;
	}
}
