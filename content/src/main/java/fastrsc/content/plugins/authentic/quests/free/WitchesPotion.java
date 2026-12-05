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
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import static fastrsc.content.api.plugins.RuneScript.delay;
import static fastrsc.content.api.plugins.RuneScript.give;
import static fastrsc.content.api.plugins.RuneScript.ifheld;
import static fastrsc.content.api.plugins.RuneScript.mes;
import static fastrsc.content.api.plugins.RuneScript.multi;
import static fastrsc.content.api.plugins.RuneScript.npcsay;
import static fastrsc.content.api.plugins.RuneScript.say;
import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.plugins.custom.minigames.micetomeetyou.MiceQuestStates.*;
import fastrsc.content.runtime.Script;

public class WitchesPotion implements QuestInterface, TalkNpcTrigger,
	OpLocTrigger,
	KillNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.WITCHS_POTION;
	}

	@Override
	public String getQuestName() {
		return "Witch's potion";
	}

	@Override
	public int getQuestPoints() {
		return Quest.WITCHS_POTION.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, final Player player) {
		player.message("Well done you have completed the witches potion quest");
		final QuestReward reward = Quest.WITCHS_POTION.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	private void hettyDialogue(Script script, Player player, Npc npc, int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
					npcsay(script, "Greetings Traveller",
						"What could you want with an old woman like me?");
					int choice = multi(
					script, 	"I am in search of a quest",
						"I've heard that you are a witch");
					if (choice == 0) {
						npcsay(script, "Hmm maybe I can think of something for you",
							"Would you like to become more proficient in the dark arts?");
						int choice2 = multi(script, false, //do not send over
							"Yes help me become one with my darker side",
							"No I have my principles and honour",
							"What you mean improve my magic?");
						if (choice2 == 0) {
							say(script, "Yes help me become one with my darker side");
							hettyDialogue(script, player, npc, Hetty.SOUNDOFIT_ALRIGHT);
						} else if (choice2 == 1) {
							say(script, "No, I have my principles and honour");
							npcsay(script, "Suit yourself, but you're missing out");
						} else if (choice2 == 2) {
							say(script, "What you mean improve my magic?");
							npcsay(script, "Yes improve your magic",
								"Do you have no sense of drama?");
							int choice4 = multi(
							script, 	"Yes I'd like to improve my magic",
								"No I'm not interested",
								"Show me the mysteries of the dark arts");
							if (choice4 == 0) {
								player.message("The witch sighs");
								hettyDialogue(script, player, npc, Hetty.SOUNDOFIT_ALRIGHT);
							} else if (choice4 == 1) {
								npcsay(script, "Many aren't to start off with",
									"But I think you'll be drawn back to this place");
							} else if (choice4 == 2) {
								hettyDialogue(script, player, npc, Hetty.SOUNDOFIT_ALRIGHT);
							}
						}
					} else if (choice == 1) {
						npcsay(
						script, 	"Yes it does seem to be getting fairly common knowledge",
							"I fear I may get a visit from the witch hunters of Falador before long");
					}
					break;
				case 1:
					npcsay(script, "So have you found the things for the potion");
					if (player.getCarriedItems().hasCatalogID(ItemId.RATS_TAIL.id())
						&& player.getCarriedItems().hasCatalogID(ItemId.EYE_OF_NEWT.id())
						&& player.getCarriedItems().hasCatalogID(ItemId.BURNTMEAT.id())
						&& player.getCarriedItems().hasCatalogID(ItemId.ONION.id())) {
						say(script, "Yes I have everthing");
						npcsay(script, "Excellent, can I have them then?");
						player.message("You pass the ingredients to Hetty");
						// The ingredients may be gone by the end of the talk, a deliberate deviation (design §2, U182).
						if (!player.getCarriedItems().hasCatalogID(ItemId.RATS_TAIL.id())
							|| !player.getCarriedItems().hasCatalogID(ItemId.EYE_OF_NEWT.id())
							|| !player.getCarriedItems().hasCatalogID(ItemId.BURNTMEAT.id())
							|| !player.getCarriedItems().hasCatalogID(ItemId.ONION.id())) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.RATS_TAIL.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.EYE_OF_NEWT.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.BURNTMEAT.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.ONION.id()));
						mes(script, "Hetty put's all the ingredients in her cauldron");
						delay(script, 3);
						mes(script, "Hetty closes her eyes and begins to chant");
						delay(script, 3);
						npcsay(script, "Ok drink from the cauldron");
						delay(script, 3);
						player.updateQuestStage(getQuestId(), 2);
					} else {
						say(script, "No not yet");
						npcsay(script, "Well remember you need to get",
							"An eye of newt, a rat's tail,some burnt meat and an onion");
					}
					break;
				case 2:
					npcsay(script, "Greetings Traveller",
						"Well are you going to drink the potion or not?");
					break;
				case -1:
					npcsay(script, "Greetings Traveller",
						"How's your magic coming along?");
					say(script, "I'm practicing and slowly getting better");
					npcsay(script, "good good");
					break;
			}
		}
		switch (cID) {
			case Hetty.SOUNDOFIT_ALRIGHT:
				npcsay(
				script, 	"Ok I'm going to make a potion to help bring out your darker self",
					"So that you can perform acts of  dark magic with greater ease",
					"You will need certain ingredients");
				say(script, "What do I need");
				npcsay(script, "You need an eye of newt, a rat's tail, an onion and a piece of burnt meat");
				player.updateQuestStage(getQuestId(), 1);
				break;
		}
	}

	private void miceToMeetYou(Script script, final Player player, final Npc npc) {
		if (!player.getCache().hasKey("mice_to_meet_you")
			|| (player.getCache().hasKey("mice_to_meet_you")
			&& player.getCache().getInt("mice_to_meet_you") == NOT_STARTED)) {
			npcsay(script, "Greetings Traveller",
				"What could you want with an old woman like me?",
				"I'm afraid that I don't have much to offer you at the moment");

			if (multi(script, "What's the matter?",
				"Alright, goodbye then") != 0) return;

			// If the player has started Witch's Potion, they already know Hetty is a witch
			if (player.getQuestStage(this) == -1 || player.getQuestStage(this) > 0) {
				npcsay(script, "As you know, I am a witch");
			} else {
				npcsay(script, "Believe it or not, I'm actually a witch");
			}

			npcsay(script, "But recently I haven't been able to do many witchy things",
				"Us witches are having a very hard time finding rats!");

			if (multi(script, "Why do you need rats?",
				"Eek! Rats!?") == -1) return;

			npcsay(script, "My sisters and I use rat tails in many of our potions",
				"Without them, our potions might as well just be toad water!",
				"Recently, our supply of rats has evaporated!");

			int option = multi(script, "What's happened to them?",
				"That's too bad. Hope you figure it out");
			if (option == 1 || option == -1) return;

			npcsay(script, "Recently, Death has moved into Varrock");

			option = multi(script, "Death?!", "Ok");
			if (option == -1) return;
			else if (option == 0) {
				npcsay(script, "Yes, Death",
					"Thanatos",
					"The Grim Reaper",
					"La Muerte",
					"whatever you want to call him");
			}

			npcsay(script, "Ever since he moved to Varrock...",
				"...all the rodents have been dying off",
				"We're convinced that he's killing them all!");

			// Set a big value to option (not important what
			option = 10;
			while (option != 3) {
				option = multi(script, "Why has Death moved to Varrock?",
					"Why is Death killing all the rats?",
					"Are you sure Death is killing all the rats?",
					"Maybe I could help",
					"Good, I don't like rats");
				if (option == -1) return;
				else if (option == 0) {
					npcsay(script, "I have no idea",
						"But it's been horrible ever since");
				} else if (option == 1) {
					npcsay(script, "I'm not sure",
						"I wonder if its to mess with us witches",
						"I don't think he's ever liked us very much");
				} else if (option == 2) {
					npcsay(script, "Obviously we can't be completely sure yet",
						"But ever since he moved in rats have been dying off");
				} else if (option == 4) {
					npcsay(script, "Fine!");
					mes(script, "Hetty looks very upset");
					delay(script, 3);
					npcsay(script, "Then a curse be upon you!");
					mes(script, "Hetty waves her arms menacingly, seemingly casting a spell!");
					delay(script, 3);
					mes(script, "After a few seconds, nothing interesting happens");
					delay(script, 3);
					npcsay(script, "Bat warts! This is why we need rat tails!");
					return;
				}
			}

			mes(script, "A grin spreads across Hetty's face");
			delay(script, 3);
			npcsay(script, "Excellent",
				"If you would, I think you should start by heading to Varrock",
				"See if you can figure anything out there",
				"For whatever reason, Death has moved into the slums",
				"You should start there");

			setvar(script, "mice_to_meet_you", TALKED_TO_HETTY);

		} else {
			final int miniquestStage = player.getCache().getInt("mice_to_meet_you");

			// We need a way to give Eak back if the player loses him.
			// The player shouldn't be able to lose Eak until stage 3
			if (!hasEak(script, player) && miniquestStage >= 3) {
				returnEak(script, player);
			}

			switch (miniquestStage) {
				case 1:
					npcsay(script, "Head on over to Varrock deary",
						"See what you can find out",
						"Come back if you find anything");
					break;
				case 2:
					npcsay(script, "Hello",
						"Did you find anything?");
					int option = multi(script, "No, not yet",
						"Yes I did!");
					if (option == 0) {
						npcsay(script, "Then what are you doing back here?",
							"Please go, and don't come back until you find something!");
					} else if (option == 1) {
						say(script, "I found Death's house",
							"It seemed to have a very strange magic coming from it",
							"I also found this little mouse");

						// If the player isn't holding Eak, we need to give them back.
						if (!ifheld(script, ItemId.EAK_THE_MOUSE.id(), 1)) {
							say(script, "But I seem to have lost it on my way back");
							mes(script, "Hetty looks quite exasperated");
							delay(script, 3);
							npcsay(script, "Luckily for you...",
								"...it seems to have followed you back here");
							mes(script, "Hetty picks up the mouse and hands it to you");
							give(script, ItemId.EAK_THE_MOUSE.id(), 1);
							delay(script, 3);
						}

						// Flavor dialog
						while (true) {
							option = multi(script, "Perhaps you could use its tail for your potion",
								"What do you think we should do with it?");
							if (option == -1) return;
							if (option == 1) break;
							mes(script, "Hetty looks at the rodent");
							delay(script, 3);
							npcsay(script, "Oh no!",
								"I couldn't use that!",
								"That's a mouse, not a rat",
								"Their tails are completely different!",
								"It would completely ruin my potion!");
						}

						mes(script, "Hetty thinks for a moment");
						delay(script, 3);
						npcsay(script, "Hmm...",
							"I wonder...",
							"You said you found him outside the house?",
							"I wonder if there is something he could tell us about Death",
							"Poor dear, it looks half-dead");
						if (multi(script, "Too bad mice can't talk",
							"You're a witch, can't you talk to it?") == -1) return;

						npcsay(script, "I could enchant the mouse to talk",
							"All I'll need is some ashes",
							"If you could bring me some, we can ask this mouse what it knows",
							"Just one small pile should do");
						setvar(script, "mice_to_meet_you", NEED_ASH_TO_ENCHANT);
					}
					break;
				case 3:
					if (!ifheld(script, ItemId.ASHES.id(), 1)) {
						npcsay(script, "Have you brought some ashes?");
						say(script, "No, not yet");
						npcsay(script, "Well please hurry");
						return;
					}

					npcsay(script, "I see you have some ashes with you!",
						"If you could please hand them over, I can get started");
					mes(script, "You hand the ashes over to Hetty");
					// The ashes may be gone by the end of the line, a deliberate deviation (design §2, U182).
					if (!player.getCarriedItems().hasCatalogID(ItemId.ASHES.id())) return;
					remove(script, ItemId.ASHES.id(), 1);
					delay(script, 3);
					mes(script, "She takes them and rubs them on the back of the mouse");
					delay(script, 3);
					mes(script, "The mouse sneezes");
					delay(script, 3);
					npcsay(script, "Jiggery pokery!",
						"Hocus pocus!",
						"Squiggly wiggly!");
					mes(script, "There is a tiny puff of smoke");
					delay(script, 3);
					mes(script, "or perhaps ash");
					delay(script, 3);
					npcsay(script, "That should do it");
					mes(script, "Hetty addresses the mouse");
					delay(script, 3);
					npcsay(script, "Hello, little mouse",
						"How do you do?");
					mes(script, "The mouse looks at Hetty, and its whiskers twitch as it begins to talk");
					delay(script, 3);
					mes(script, "@yel@Little mouse: Hello!");
					delay(script, 3);
					mes(script, "@yel@Little mouse: My name is Eak!");
					delay(script, 3);
					mes(script, "Eak beams around at you and Hetty");
					delay(script, 3);
					npcsay(script, "Hello, Eak",
						"We were wondering you could could help us",
						"We need to find out about that house you were hanging around");
					mes(script, "Eak looks a little sad");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: Unfortunately I don't know anything");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: I'd be happy to help, but...");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: ...if I were to try to go inside the house...");
					delay(script, 3);
					mes(script, "@yel@Eak the Mouse: ...I'd die");
					delay(script, 3);
					mes(script, "Hetty thinks for a moment");
					delay(script, 3);
					npcsay(script, "I have an idea",
						"My sister, Betty might be able to help us",
						"She's been researching a way to protect rodents from Death's magic",
						"We just haven't found any left alive to test her magic on");
					mes(script, "Hetty addresses you");
					npcsay(script, "You should take Eak to my sister, Betty",
						"She runs a store in Port Sarim",
						"With her magical protection...",
						"Eak should be able to sneak into Death's house",
						"Maybe we can figure out why he's come and get rid of him",
						"Or find a way to convince him to stop killing rats",
						"Good luck");
					setvar(script, "mice_to_meet_you", EAK_CAN_TALK);
					break;
				case 4:
				case 5:
				case 6:
					npcsay(script, "Have you been to see my sister yet?",
						"She should be able to protect Eak from Death's magic",
						"We need Eak to sneak into Death's house and find out what's going on");
					break;
				case -1:
					npcsay(script, "Thank you for handling the Death problem",
						"I can see signs that rodents are starting to come back",
						"Give it a couple weeks and they should be all over",
						"By the way",
						"If you ever happen to lose Eak, just come back to me",
						"I should be able to find them for you");
				default:
					npcsay(script, "Ask Eak if you need help",
						"They're pretty clever!",
						"Also, if you ever lose them, come back to me",
						"Eak will probably come back here");
					break;
			}
		}
	}

	private boolean hasEak(Script script, final Player player) {
		return ifheld(script, ItemId.EAK_THE_MOUSE.id(), 1)
			|| player.getBank().hasItemId(ItemId.EAK_THE_MOUSE.id());
	}

	private void returnEak(Script script, final Player player) {
		say(script, "I've lost Eak!");
		npcsay(script, "You fool",
			"Luckily they've come back here",
			"You need to keep a better eye on them");
		mes(script, "Hetty hands you Eak");
		give(script, ItemId.EAK_THE_MOUSE.id(), 1);
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		if (npc.getID() == NpcId.HETTY.id()) {
			if (config(script).MICE_TO_MEET_YOU_EVENT) {
				int witchPotionStage = player.getQuestStage(this);
				int miceToMeetYouStage = player.getCache().hasKey("mice_to_meet_you") ? player.getCache().getInt("mice_to_meet_you") : 0;
				// If Witch's Potion is in progress, we want to skip this next bit and just go straight to the quest dialogue
				if (witchPotionStage == 0 || witchPotionStage == -1) {
					// If Mice to Meet You is in progress, we'll go straight to that
					if (miceToMeetYouStage > 0) {
						miceToMeetYou(script, player, npc);
						return;
					} else {
						// If neither are in progress (not started or completed), we'll ask
						int choice = multi(script, false,
							"Witch's Potion",
							"Mice to Meet You");
						if (choice == -1) {
							return;
						} else if (choice == 1) {
							miceToMeetYou(script, player, npc);
							return;
						}
					}
				}
			} else if (player.getCache().hasKey("mice_to_meet_you") && !hasEak(script, player)) {
				returnEak(script, player);
				return;
			}

			hettyDialogue(script, player, npc, -1);
		} /*else if (n.getID() == NpcId.RAT_WITCHES_POTION.id()) { // This is not proven to be authentic, the earliest reference for this is Moparscape Classic Punkrocker's quest version from July 2009
			if (p.getQuestStage(this) >= -1) {
				p.message("Rats can't talk!");
			}
		}*/
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (command.equals("drink from") && obj.getID() == 147
			&& obj.getX() == 316 && obj.getY() == 666) {
			if (player.getQuestStage(this) != 2) {
				say(script, "I'd rather not",
					"It doesn't look very tasty");
			} else {
				mes(script, "You drink from the cauldron");
				delay(script, 3);
				mes(script, "You feel yourself imbued with power");
				delay(script, 3);
				player.sendQuestComplete(script, Quests.WITCHS_POTION);
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.HETTY.id() /*|| n.getID() == NpcId.RAT_WITCHES_POTION.id()*/;
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 147 && command.equals("drink from");
	}

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return n.getID() == NpcId.RAT_WITCHES_POTION.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (player.getQuestStage(this) >= 1) {
			player.getWorld().registerItem(new GroundItem(player.getWorld(), ItemId.RATS_TAIL.id(), n.getX(), n.getY(), 1, player));
		}
	}

	class Hetty {
		public static final int SOUNDOFIT_ALRIGHT = 0;
	}
}
