package fastrsc.content.plugins.custom.minigames.estersbunnies;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Minigames;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.MiniGameInterface;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class Ester implements TalkNpcTrigger, MiniGameInterface {

	@Override
	public int getMiniGameId() {
		return Minigames.ESTERS_BUNNIES;
	}

	@Override
	public String getMiniGameName() {
		return ("Ester's Bunnies");
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, final Player player) {
		player.getCache().set("esters_bunnies", -1);
		player.getCache().set("ester_rings", 1);
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		if (blockTalkNpc(player, npc)) {
			nodefault(script);

			int stage = 0;
			if (player.getCache().hasKey("esters_bunnies")) {
				stage = player.getCache().getInt("esters_bunnies");
			}

			// If the event is not enabled and the player hasn't finished the quest
			if (!Functions.config(script).ESTERS_BUNNIES_EVENT && stage != -1) {
				npcsay(script, "Hello there!",
					"Welcome to my home",
					"I'm a bit busy at the moment, but feel free to talk to my husband upstairs",
					"Don't mind the rabbits");
				return;
			}

			switch (stage) {
				case 0:
					beginQuest(script, player);
					break;
				case 1:
				case 2:
					npcsay(script, "Oh my this is so stressful",
						"How's it coming along? Have you found my bunnies?");
					ArrayList<String> options = new ArrayList<String>();
					options.add("About those riddles");
					options.add("Who is that man upstairs?");

					if (ifheld(script, ItemId.RABBITS_FOOT_ONE.id(), 1)
						|| ifheld(script, ItemId.RABBITS_FOOT_TWO.id(), 2)
						|| ifheld(script, ItemId.RABBITS_FOOT_THREE.id(), 2)
						|| ifheld(script, ItemId.RABBITS_FOOT_FOUR.id(), 2)
						|| ifheld(script, ItemId.RABBITS_FOOT_FIVE.id(), 2)) {
						options.add("I have some of their feet");
					}

					final int option = multi(script, options.toArray(new String[0]));
					if (option == 0) {
						riddles(script, player);
					} else if (option == 1) {
						npcsay(script, "Oh, that's my husband",
							"I know what you're thinking",
							"Why don't I ask him to go get my bunnies?",
							"He used to be an adventurer, quite like yourself",
							"But there was an accident at an archery range",
							"He can't really do much with a shattered kneecap",
							"So now he just stays inside all day",
							"And his sword just sits on the ground, collecting dust",
							"I'm sure he wouldn't even mind if you just took it");
					} else if (option == 2) {
						npcsay(script, "That's great!",
							"But please hold onto them until you have all 5",
							"I'm afraid I'll lose them if I take them now");
					}
					break;
				case 3:
					npcsay(script, "Hello",
						"Did you manage to find my bunnies?");
					if (ifheld(script, ItemId.RABBITS_FOOT_ONE.id(), 1)
						&& ifheld(script, ItemId.RABBITS_FOOT_TWO.id(), 1)
						&& ifheld(script, ItemId.RABBITS_FOOT_THREE.id(), 1)
						&& ifheld(script, ItemId.RABBITS_FOOT_FOUR.id(), 1)
						&& ifheld(script, ItemId.RABBITS_FOOT_FIVE.id(), 1)) {

						say(script, "Yes! I have all of their feet right here");
						npcsay(script, "Excellent!", "Hand them over please");
						mes(script, "You hand the rabbit feet over to Ester");
						delay(script, 3);
						// The feet may be gone by the end of the wait, a deliberate deviation (design §2, U182).
						if (!ifheld(script, ItemId.RABBITS_FOOT_ONE.id(), 1)
							|| !ifheld(script, ItemId.RABBITS_FOOT_TWO.id(), 1)
							|| !ifheld(script, ItemId.RABBITS_FOOT_THREE.id(), 1)
							|| !ifheld(script, ItemId.RABBITS_FOOT_FOUR.id(), 1)
							|| !ifheld(script, ItemId.RABBITS_FOOT_FIVE.id(), 1)) return;
						remove(script, ItemId.RABBITS_FOOT_ONE.id(), 1);
						remove(script, ItemId.RABBITS_FOOT_TWO.id(), 1);
						remove(script, ItemId.RABBITS_FOOT_THREE.id(), 1);
						remove(script, ItemId.RABBITS_FOOT_FOUR.id(), 1);
						remove(script, ItemId.RABBITS_FOOT_FIVE.id(), 1);
						player.getCache().set("esters_bunnies", 4);
						npcsay(script, "Now I can get started-",
							"Oh wait...",
							"Oh no!",
							"It seems while I was occupied with the bunnies",
							"My magical duck has also gotten away!",
							"Can you please help me find it?");
						magicDuck(script, player);

					} else {
						say(script, "No not yet");
						npcsay(script, "Well, bring me their feet when you have them please",
							"Easter doesn't last forever");
					}
					break;
				case 4:
					npcsay(script, "Please can you help me find my magic duck?");
					magicDuck(script, player);
					break;
				case 5:
					npcsay(script, "Have you found my duck yet?",
						"I need one of his eggs");
					say(script, "No, not yet");
					npcsay(script, "Okay",
						"Just remember that I think he is with his friend",
						"And I think his friend is a jolly boar");
					break;
				case 6:
					say(script, "I got the egg!");
					npcsay(script, "Oh wonderful",
						"Give it here and I can finally get started!");
					if (ifheld(script, ItemId.EASTER_EGG.id(), 1)) {
						remove(script, ItemId.EASTER_EGG.id(), 1);
						mes(script, "You hand Ester the egg");
						delay(script, 3);
						mes(script, "She gathers the lucky rabbit feet and the egg");
						delay(script, 3);
						npcsay(script, "eggius bunnius maximus!");
						mes(script, "With a crack, Ester is now holding two rings");
						delay(script, 3);
						npcsay(script, "It worked!",
							"I guess you could say that makes me pretty...");
						delay(script, 3);
						npcsay(script, "egg-static");
						delay(script, 3);
						npcsay(script, "Anyways, I want you to have these",
							"The best Easter gifts ever",
							"Try them on and see what happens");
						give(script, ItemId.RING_OF_BUNNY.id(), 1);
						give(script, ItemId.RING_OF_EGG.id(), 1);
						mes(script, "Ester hands you the two rings");
						delay(script, 3);
						npcsay(script, "Thank you again for all your help!");
						say(script, "Your welcome");
						mes(script, "You have completed the Ester's Bunnies Miniquest!");
						player.sendMiniGameComplete(this.getMiniGameId(), Optional.empty());
					} else {
						say(script, "Oh wait",
							"I seem to have lost it");
						npcsay(script, "Oh no!",
							"Well, you'll have to go get another one",
							"Otherwise I can't preform the enchantment");
					}
					break;
				case -1:
					npcsay(script, "Thank you again for helping me");
					final int choice = multi(script, "What should I do if I lose my rings?",
						"Who is that man upstairs?",
						"Your welcome");
					if (choice == 0) {
						npcsay(script, "You can talk to my friend Thessalia",
							"She'll be able to give you new ones");
					} else if (choice == 1) {
						npcsay(script, "Oh, that's my husband",
							"He used to be an adventurer, quite like yourself",
							"But there was an accident at an archery range",
							"He can't really do much with a shattered kneecap",
							"So now he just stays inside all day",
							"And his sword just sits on the ground, collecting dust",
							"I'm sure he wouldn't even mind if you just took it");
					}
					break;
			}
		}
	}

	public void magicDuck(Script script, final Player player) {
		int option = multi(script, "You have a magic duck?",
			"No, I'm done helping you",
			"Of course I'll help you");
		if (option == 0) {
			npcsay(script, "Yes he's the last piece of the puzzle",
				"I need one of his magic eggs to finish my enchantment",
				"I promise this is the last thing I need");
			magicDuck(script, player);
		} else if (option == 1) {
			npcsay(script, "Alright I understand",
				"But if you change your mind, I'll be here");
		} else if (option == 2) {
			say(script, "Do you have any idea where he went?",
				"Did he leave a riddle too?");
			npcsay(script, "No",
				"But I do remember that he talked about a place he liked",
				"I think he had a friend there?",
				"He talked about a jolly boar");
			player.getCache().set("esters_bunnies", 5);
		}
	}

	public void riddles(Script script, final Player player) {
		while (true) {
			int option = multi(script, false, "What is the first riddle?",
				"What is the second riddle?",
				"What is the third riddle?",
				"What is the fourth riddle?",
				"More");
			switch (option) {
				case 0:
					say(script, "What is the first riddle?");
					npcsay(script, "Let's see...",
						"\"I'm a bunny that likes the ocean",
						"My neighbor has a redberry pie addiction\"",
						"What do you suppose that means?");
					break;
				case 1:
					say(script, "What is the second riddle?");
					npcsay(script, "Let's see...",
						"\"I'm a bunny that likes the forest",
						"Those that are behind castles are the best\"",
						"That could be anywhere");
					break;
				case 2:
					say(script, "What is the third riddle?");
					npcsay(script, "Let's see...",
						"\"I'm a bunny that likes it hot",
						"Find me south of a mining plot\"",
						"These are making my head hurt");
					break;
				case 3:
					say(script, "What is the fourth riddle?");
					npcsay(script, "Let's see...",
						"\"I'm a bunny that likes things scary",
						"Witches, ghosts, and spiders, hairy\"",
						"Where in the world could that be?");
					break;
				case 4:
					// More options
					option = multi(script, false, "What is the fifth riddle?",
						"I'll go find your bunnies now");
					if (option == 0) {
						say(script, "What is the fifth riddle?");
						npcsay(script, "Let's see...",
							"\"I'm a bunny that likes ice",
							"Too bad none of my neighbors are very nice.\"",
							"I can't even begin to imagine...");
					} else if (option == 1) {
						say(script, "I'll go find your bunnies now");
						return;
					} else {
						return;
					}
					break;
				default:
					return;
			}
		}
	}

	public void beginQuest(Script script, final Player player) {
		npcsay(script, "Oh no, oh no. Where did they run off to?");
		npcsay(script, "They can't have gotten far, but I can't figure this out");

		if (multi(script, false, "What's the matter?", "Say nothing") != 0) return;

		say(script, "err... What's the matter?");
		npcsay(script, "My bunnies!",
			"I had five bunnies but they've ran off",
			"I don't know where they went",
			"They've left me riddles that I assume will lead to their locations",
			"But I'm hopeless when it comes to this stuff!");

		int option = 0;
		while (option != 3) {
			option = multi(script, "Wait, how did your bunnies leave you riddles?",
				"Why would they leave you riddles if they ran off?",
				"Why can't you just buy new bunnies?",
				"I'll help you find your bunnies");
			switch (option) {
				case 0:
					npcsay(script, "They're magic bunnies",
						"They're a lot smarter than your average bunny",
						"They pull tricks on me all the time");
					break;
				case 1:
					npcsay(script, "I don't know",
						"I'll have to ask them when I find them");
					break;
				case 2:
					npcsay(script, "They're magic bunnies",
						"Their feet are extra lucky",
						"I need them for a magic enchantment that I'm working on",
						"I'm trying to make the best Easter present ever!");
					break;
				case 3:
					// Fall out off the loop
					break;
				default:
					return;
			}
		}

		// The player has just said "I'll help you find your bunnies"
		npcsay(script, "Oh you will?",
			"Thank you so much!");
		setvar(script, "esters_bunnies", 1);
		riddles(script, player);
	}

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.ESTER.id();
	}
}
