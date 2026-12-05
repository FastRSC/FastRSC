package fastrsc.content.plugins.authentic.quests.members.digsite;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DigsiteStudents implements TalkNpcTrigger, UseNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.STUDENT_ORANGE.id() || n.getID() == NpcId.STUDENT_PURPLE.id() || n.getID() == NpcId.STUDENT_GREEN.id();
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return (npc.getID() == NpcId.STUDENT_ORANGE.id() || npc.getID() == NpcId.STUDENT_PURPLE.id() || npc.getID() == NpcId.STUDENT_GREEN.id())
			&& (item.getCatalogId() == ItemId.CRACKED_ROCK_SAMPLE.id() || item.getCatalogId() == ItemId.ROCK_SAMPLE_ORANGE.id()
			|| item.getCatalogId() == ItemId.ROCK_SAMPLE_PURPLE.id() || item.getCatalogId() == ItemId.ROCK_SAMPLE_GREEN.id())
			&& !item.getNoted();
	}

	/**
	 * Rock sample: 1149 = PURPLE STUDENT
	 */

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.STUDENT_ORANGE.id()) {
			switch (player.getQuestStage(Quests.DIGSITE)) {
				case 0:
				case 1:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Hello there, as you can see I am a student");
					say(script, player, n, "What are you doing here ?");
					npcsay(script, player, n, "Oh I'm studying for the earth sciences exam");
					say(script, player, n, "Interesting....perhaps I should study it as well...");
					break;
				case 2:
					say(script, player, n, "Hello there");
					if (player.getCache().hasKey("student_orange_c")) { // completed orange student help
						npcsay(script, player, n, "How's it going ?");
						say(script, player, n, "There are more exam questions I'm stuck on");
						npcsay(script, player, n, "Hey, i'll tell you what I've learned, that may help",
							"The elligible people to use the digsite are:",
							"All that have passed the appropriate earth sciences exams");
						say(script, player, n, "Thanks for the information");
					} else if (player.getCache().hasKey("student_orange_s")) { // started orange student help
						if (player.getCarriedItems().hasCatalogID(ItemId.ROCK_SAMPLE_ORANGE.id(), Optional.of(false))) {
							giveRock(script, player, n);
						} else {
							say(script, player, n, "How's the study going ?");
							npcsay(script, player, n, "I'm getting there",
								"Have you found my rock sample yet ?");
							say(script, player, n, "No sorry, not yet");
							npcsay(script, player, n, "Oh dear, I hope it didn't fall into the stream",
								"I might never find it again...");
						}
					} else {
						say(script, player, n, "Can you help me with the earth sciences exams at all?");
						npcsay(script, player, n, "I can't do anything unless I find my rock sample");
						say(script, player, n, "Hey this rings a bell");
						npcsay(script, player, n, "?");
						say(script, player, n, "So if I find it you'll help me ?");
						npcsay(script, player, n, "I sure will");
						say(script, player, n, "Any ideas where it may be ?");
						npcsay(script, player, n, "All I remember is that I was working near the tents when I lost it...");
						say(script, player, n, "Okay I'll see what I can do ");
						player.getCache().store("student_orange_s", true); // started orange student help
					}
					break;
				case 3:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "How's it going ?");
					say(script, player, n, "There are more exam questions I'm stuck on");
					npcsay(script, player, n, "Hey, i'll tell you what I've learned, that may help",
						"Correct sample transportation:",
						"Samples taken in rough form, kept only in sealed containers");
					say(script, player, n, "Thanks for the information");
					if (!player.getCache().hasKey("student_orange_exam2")) {
						player.getCache().store("student_orange_exam2", true);
					}
					break;
				case 4:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "How's it going ?");
					say(script, player, n, "There are more exam questions I'm stuck on");
					npcsay(script, player, n, "Hey, i'll tell you what I've learned, that may help",
						"The proper technique for handling bones is:",
						"Handle bones very carefully, and keep away from other samples");
					say(script, player, n, "Thanks for the information");
					if (!player.getCache().hasKey("student_orange_exam3")) {
						player.getCache().store("student_orange_exam3", true);
					}
					break;
				case 5:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Thanks a lot for finding my rock sample",
						"See you again");
					break;
				case 6:
				case -1:
					npcsay(script, player, n, "Hey it's the great explorer!",
						"Well done for finding the altar");
					break;
			}
		}
		else if (n.getID() == NpcId.STUDENT_GREEN.id()) {
			switch (player.getQuestStage(Quests.DIGSITE)) {
				case 0:
				case 1:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Oh hi, i'm studying hard for an exam");
					say(script, player, n, "What exam is that ?");
					npcsay(script, player, n, "It's the earth sciences exam");
					say(script, player, n, "Interesting....");
					break;
				case 2:
					say(script, player, n, "Hello there");
					if (player.getCache().hasKey("student_green_c")) {
						npcsay(script, player, n, "How's it going ?");
						say(script, player, n, "I need more help with the exam");
						npcsay(script, player, n, "Well okay, this is what I have learned since I last spoke to you...",
							"The study of earthsciences is:",
							"The study of the earth, It's contents and It's history");
						say(script, player, n, "Okay I'll remember that");
					} else if (player.getCache().hasKey("student_green_s")) { // started green student help

						if (player.getCarriedItems().hasCatalogID(ItemId.ROCK_SAMPLE_GREEN.id(), Optional.of(false))) {
							giveRock(script, player, n);
						} else {
							say(script, player, n, "How's the study going ?");
							npcsay(script, player, n, "Very well thanks",
								"Have you found my rock sample yet ?");
							say(script, player, n, "No sorry, not yet");
							npcsay(script, player, n, "Oh well...",
								"I am sure it's been picked up",
								"Couldn't you try looking through some pockets ?");
						}
					} else {
						say(script, player, n, "Can you help me with the earth sciences exams at all?");
						npcsay(script, player, n, "Well...maybe I will if you help me with something");
						say(script, player, n, "What's that ?");
						npcsay(script, player, n, "I have lost my rock sample");
						say(script, player, n, "What does it look like ?");
						npcsay(script, player, n, "Err....like a rock!");
						say(script, player, n, "Well that's not too helpful",
							"Can you remember where you last had it ?");
						npcsay(script, player, n, "It was around here for sure",
							"Maybe someone picked it up ?");
						say(script, player, n, "Okay I'll have a look for you");
						player.getCache().store("student_green_s", true); // started green student help
					}
					break;
				case 3:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "How's it going ?");
					say(script, player, n, "I need more help with the exam");
					npcsay(script, player, n, "Well okay, this is what I have learned since I last spoke to you...",
						"Correct rockpick usage:",
						"Always handle with care, strike the rock cleanly on it's cleaving point");
					say(script, player, n, "Okay I'll remember that");
					if (!player.getCache().hasKey("student_green_exam2")) {
						player.getCache().store("student_green_exam2", true);
					}
					break;
				case 4:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "How's it going ?");
					say(script, player, n, "I need more help with the exam");
					npcsay(script, player, n, "Well okay, this is what I have learned since I last spoke to you...",
						"Specimen brush use:",
						"Brush carefully and slowly, using short strokes");
					say(script, player, n, "Okay I'll remember that");
					if (!player.getCache().hasKey("student_green_exam3")) {
						player.getCache().store("student_green_exam3", true);
					}
					break;
				case 5:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Thanks for your help, I'll pass these exams yet!",
						"See you later");
					break;
				case 6:
				case -1:
					npcsay(script, player, n, "Oh hi again",
						"News of your find has spread fast",
						"You are quite famous around here now");
					break;
			}
		}
		else if (n.getID() == NpcId.STUDENT_PURPLE.id()) {
			switch (player.getQuestStage(Quests.DIGSITE)) {
				case 0:
				case 1:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Hi there, I'm studying for the earth sciences exam");
					say(script, player, n, "Interesting....This exam seems to be a popular one!");
					break;
				case 2:
					say(script, player, n, "Hello there");
					if (player.getCache().hasKey("student_purple_c")) { // completed purple student help
						npcsay(script, player, n, "How's it going ?");
						say(script, player, n, "I am stuck on some more exam questions");
						npcsay(script, player, n, "Okay, I'll tell you my latest notes...",
							"The proper health and safety points are:",
							"Gloves and boots to be worn at all times, proper tools must be used");
						say(script, player, n, "Great, thanks for your advice");
					} else if (player.getCache().hasKey("student_purple_s")) { // started purple student help
						if (player.getCarriedItems().hasCatalogID(ItemId.ROCK_SAMPLE_PURPLE.id(), Optional.of(false))) {
							giveRock(script, player, n);
						} else {
							say(script, player, n, "How's the study going ?");
							npcsay(script, player, n, "Very well thanks",
								"Have you found my rock sample yet ?");
							say(script, player, n, "No sorry, not yet");
							npcsay(script, player, n, "I'm sure it's just outside the digsite somewhere...");
						}
					} else {
						say(script, player, n, "Can you help me with the exams at all?");
						npcsay(script, player, n, "I can if you help me...");
						say(script, player, n, "How can I do that");
						npcsay(script, player, n, "I have lost my rock sample");
						say(script, player, n, "What you as well ?");
						npcsay(script, player, n, "Err, yes it's gone somewhere");
						say(script, player, n, "Do you know where you dropped it ?");
						npcsay(script, player, n, "Well, I was doing a lot of walking that day...",
							"Oh yes, that's right...",
							"We were studying ceramics in fact",
							"I found some pottery...",
							"And it seemed to match the design that is on those large urns...",
							"...I was in the process of checking this out",
							"And when we got back to the centre...",
							"My rock sample had gone");
						say(script, player, n, "Leave it to me, I'll find it");
						npcsay(script, player, n, "Oh great!");
						player.getCache().store("student_purple_s", true); // started purple student help
					}
					break;
				case 3:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "How's it going ?");
					say(script, player, n, "I am stuck on some more exam questions");
					npcsay(script, player, n, "Okay, I'll tell you my latest notes...",
						"Finds handling:",
						"Finds must be carefully handled, and gloves worn");
					say(script, player, n, "Great, thanks for your advice");
					if (!player.getCache().hasKey("student_purple_exam2")) {
						player.getCache().store("student_purple_exam2", true);
					}
					break;
				case 4:
					if (player.getCache().hasKey("student_purple_exam3")) {
						say(script, player, n, "Hello there");
						npcsay(script, player, n, "Hi, the opal looks magnificent",
							"Thanks for everything you've done for me");
					} else if (player.getCache().hasKey("student_purple_opal")) {
						say(script, player, n, "Hello there");
						npcsay(script, player, n, "Oh hi again",
							"Did you bring me the opal ?");
						if (player.getCarriedItems().hasCatalogID(ItemId.UNCUT_OPAL.id(), Optional.of(false))) { // OPAL
							say(script, player, n, "Would that opal look like this by any chance ?");
							// The opal may be gone by the end of the line, a deliberate deviation (design §2, U182).
							if (player.getCarriedItems().remove(new Item(ItemId.UNCUT_OPAL.id())) == -1) return;
							player.getCache().store("student_purple_exam3", true); // completed purple student help
							player.getCache().remove("student_purple_opal"); // remove started purple student help
							npcsay(script, player, n, "Wow, great you've found one",
								"This will look beautiful set in my necklace",
								"Thanks for that, now I'll tell you what I know...",
								"Sample preparation:",
								"Samples cleaned and carried only in specimen jars");
							say(script, player, n, "Great, thanks for your advice");
						} else {
							say(script, player, n, "I haven't found one yet");
							npcsay(script, player, n, "Oh well, tell me when you do");
						}
					} else {
						say(script, player, n, "Hello there");
						npcsay(script, player, n, "What, you want more help ?");
						say(script, player, n, "Err... yes please!");
						npcsay(script, player, n, "Well.. it's going to cost you...");
						say(script, player, n, "Oh, well how much ?");
						npcsay(script, player, n, "I'll tell you what I would like...",
							"A precious stone, I don't find many of these",
							"My favourite is an opal, they are beautiful",
							"...Just like me",
							"Tee hee hee !");
						say(script, player, n, "Err... okay I'll see what I can do");
						if (!player.getCache().hasKey("student_purple_opal")) {
							player.getCache().store("student_purple_opal", true);
						}
					}
					break;
				case 5:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Thanks for your help, I'll pass these exams yet!",
						"See you later");
					break;
				case 6:
				case -1:
					npcsay(script, player, n, "Hi there",
						"Thanks again, hey maybe I'll be asking you",
						"For help next time...",
						"It seems you are something of an expert now !");
					break;
			}
		}
	}

	// correct rock passed at correct time
	private void giveRock(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.STUDENT_ORANGE.id()) {
			say(script, player, npc, "Look what I found");
			// The sample may be gone by the end of the line, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.ROCK_SAMPLE_ORANGE.id())) == -1) return;
			player.getCache().store("student_orange_c", true); // store completed orange student help
			player.getCache().remove("student_orange_s"); // remove started orange student help
			npcsay(script, player, npc, "Excellent!",
				"I'm so happy",
				"Let me now help you with your exams...",
				"The elligible people to use the digsite are:",
				"All that have passed the appropriate earth sciences exams");
			say(script, player, npc, "Thanks for the information");
		} else if (npc.getID() == NpcId.STUDENT_GREEN.id()) {
			say(script, player, npc, "Hi, is this your rock sample ?");
			// The sample may be gone by the end of the line, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.ROCK_SAMPLE_GREEN.id())) == -1) return;
			player.getCache().store("student_green_c", true); // completed green student help
			player.getCache().remove("student_green_s"); // remove started green student help
			npcsay(script, player, npc, "Oh wow! you've found it!",
				"Thank you so much",
				"I'll be glad to tell you what I know about the exam",
				"The study of earthsciences is:",
				"The study of the earth, It's contents and It's history");
			say(script, player, npc, "Okay I'll remember that");
		} else if (npc.getID() == NpcId.STUDENT_PURPLE.id()) {
			say(script, player, npc, "Guess what I found ?");
			// The sample may be gone by the end of the line, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.ROCK_SAMPLE_PURPLE.id())) == -1) return;
			player.getCache().store("student_purple_c", true); // completed purple student help
			player.getCache().remove("student_purple_s"); // remove started purple student help
			npcsay(script, player, npc, "Hey! my sample!",
				"Thanks ever so much",
				"Let me help you with those questions now",
				"The proper health and safety points are:",
				"Gloves and boots to be worn at all times, proper tools must be used");
			say(script, player, npc, "Great, thanks for your advice");
		}
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		int cId;
		int dId = RockDialogue.NONE;
		if (item.getCatalogId() == ItemId.CRACKED_ROCK_SAMPLE.id()) {
			dId = RockDialogue.CRACKED_ROCK;
		} else if (npc.getID() == NpcId.STUDENT_ORANGE.id()) {
			cId = player.getQuestStage(Quests.DIGSITE) >= 3 || player.getQuestStage(Quests.DIGSITE) == -1 || player.getCache().hasKey("student_orange_c")
				? Progress.GAVE_ROCK : (player.getCache().hasKey("student_orange_s") ? Progress.REQUESTED_ROCK : Progress.NOT_STARTED);
			if (cId == Progress.REQUESTED_ROCK) {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_ORANGE.id()) {
					giveRock(script, player, npc);
				} else {
					dId = RockDialogue.INCORRECT_ROCK;
				}
			} else if (cId == Progress.NOT_STARTED) {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_ORANGE.id()) {
					mes(script, "I am not sure why I am giving this rock to the student...");
					delay(script, 3);
				} else {
					mes(script, "Perhaps I should speak to him first");
					delay(script, 3);
				}
			} else {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_ORANGE.id()) {
					dId = RockDialogue.ALREADY_GAVE;
				} else {
					dId = RockDialogue.INCORRECT_ROCK;
				}
			}
		} else if (npc.getID() == NpcId.STUDENT_GREEN.id()) {
			cId = player.getQuestStage(Quests.DIGSITE) >= 3 || player.getQuestStage(Quests.DIGSITE) == -1 || player.getCache().hasKey("student_green_c")
				? Progress.GAVE_ROCK : (player.getCache().hasKey("student_green_s") ? Progress.REQUESTED_ROCK : Progress.NOT_STARTED);
			if (cId == Progress.REQUESTED_ROCK) {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_GREEN.id()) {
					giveRock(script, player, npc);
				} else {
					dId = RockDialogue.INCORRECT_ROCK;
				}
			} else if (cId == Progress.NOT_STARTED) {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_GREEN.id()) {
					mes(script, "I am not sure why I am giving this rock to the student...");
					delay(script, 3);
				} else {
					mes(script, "Perhaps I should speak to him first");
					delay(script, 3);
				}
			} else {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_GREEN.id()) {
					dId = RockDialogue.ALREADY_GAVE;
				} else {
					dId = RockDialogue.INCORRECT_ROCK;
				}
			}
		} else if (npc.getID() == NpcId.STUDENT_PURPLE.id()) {
			cId = player.getQuestStage(Quests.DIGSITE) >= 3 || player.getQuestStage(Quests.DIGSITE) == -1 || player.getCache().hasKey("student_purple_c")
				? Progress.GAVE_ROCK : (player.getCache().hasKey("student_purple_s") ? Progress.REQUESTED_ROCK : Progress.NOT_STARTED);
			if (cId == Progress.REQUESTED_ROCK) {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_PURPLE.id()) {
					giveRock(script, player, npc);
				} else {
					dId = RockDialogue.INCORRECT_ROCK;
				}
			} else if (cId == Progress.NOT_STARTED) {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_PURPLE.id()) {
					mes(script, "I am not sure why I am giving this rock to the student...");
					delay(script, 3);
				} else {
					mes(script, "Perhaps I should speak to her first");
					delay(script, 3);
				}
			} else {
				if (item.getCatalogId() == ItemId.ROCK_SAMPLE_PURPLE.id()) {
					dId = RockDialogue.ALREADY_GAVE;
				} else {
					dId = RockDialogue.INCORRECT_ROCK;
				}
			}
		}

		if (dId == RockDialogue.ALREADY_GAVE) {
			npcsay(script, player, npc, "Uh? you've already given me my rock sample back!");
		} else if(dId == RockDialogue.INCORRECT_ROCK || dId == RockDialogue.CRACKED_ROCK) {
			player.playerServerMessage(MessageType.QUEST, "You give the rock sample to the student");
			say(script, player, npc, "Is this your sample ?");
			if (dId == RockDialogue.INCORRECT_ROCK) {
				npcsay(script, player, npc, "Oh dear, no it's not", "It looks a bit like this, but not the same...");
			} else if (dId == RockDialogue.CRACKED_ROCK) {
				if (npc.getID() == NpcId.STUDENT_GREEN.id()) {
					npcsay(script, player, npc, "This ? oh no...", "mine wasn't in two pieces");
				} else if (npc.getID() == NpcId.STUDENT_ORANGE.id()) {
					npcsay(script, player, npc, "This broken rock ?", "I hope not!");
				} else if (npc.getID() == NpcId.STUDENT_PURPLE.id()) {
					// no captured dialogue from any sources - recreated
					npcsay(script, player, npc, "This one cracked ?", "don't think so.");
				}
			}
		}
	}

	class Progress {
		public static final int NOT_STARTED = 0;
		public static final int REQUESTED_ROCK = 1;
		public static final int GAVE_ROCK = 2;
	}

	class RockDialogue {
		public static final int NONE = -1;
		public static final int ALREADY_GAVE = 0;
		public static final int INCORRECT_ROCK = 1;
		public static final int CRACKED_ROCK = 2;
	}
}
