package fastrsc.content.plugins.custom.minigames;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.Damage;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.compareItemsIds;
import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class ArmyOfObscurity implements OpInvTrigger, UseInvTrigger, TalkNpcTrigger {
	public static final String CACHE_KEY = "army_of_obscurity";

	public static final int STAGE_COMPLETED = -1;
	public static final int STAGE_NOT_STARTED = 0;
	public static final int STAGE_AGREED_TO_GET_BOOK = 1;
	public static final int STAGE_TALKED_TO_RELDO = 2;
	public static final int STAGE_ATTEMPTED_TO_TAKE_BOOK = 3;
	public static final int STAGE_TOLD_ASH_WORDS_BAD = 4;
	public static final int STAGE_GOT_NEW_WORD = 5;
	public static final int STAGE_OBTAINED_NECRONOMICON = 6;
	public static final int STAGE_OFF_TO_MUSEUM = 7;
	public static final int STAGE_OBTAINED_AMULET = 8;

	private static void teleportPlayer(Script script, Player player) {
		mes(script, "You reach for the book...");
		delay(script, 5);
		mes(script, "As you do so you feel a low rumble");
		delay(script, 5);
		mes(script, "An otherworldy voice cries out"); // this is ash's dad in the future reaching back into the past to chastize the player
		delay(script, 5);
		mes(script, "@yel@MORTAL FOOL! YOU HAVE USED THE WRONG WORDS!");
		delay(script, 5);
		player.teleport(161, 453, true);
	}

	public static void searchBookcase(Script script, Player player, int stage) {
		if (stage == STAGE_TALKED_TO_RELDO) {
			mes(script, "You search the bookcase...");
			delay(script, 5);
			mes(script, "You see an odd-looking book");
			delay(script, 5);
			mes(script, "Necronomicon ex mortis");
			delay(script, 5);
			say(script, "This must be it",
				"Now what were the words...",
				"Klatoo...",
				"Verata...",
				"Nectar!");
			teleportPlayer(script, player);
			setStage(player, STAGE_ATTEMPTED_TO_TAKE_BOOK);
		} else if (stage == STAGE_ATTEMPTED_TO_TAKE_BOOK) {
			mes(script, "As you reach for the book");
			delay(script, 5);
			mes(script, "You stop to reconsider");
			delay(script, 5);
			mes(script, "Perhaps it wouldn't be very smart to try taking the book again");
			delay(script, 5);
			mes(script, "without knowing the correct words");
		} else if (stage == STAGE_GOT_NEW_WORD) {
			mes(script, "You search the bookcase...");
			delay(script, 5);
			mes(script, "And locate the book again");
			delay(script, 5);
			mes(script, "Necronomicon ex mortis");
			delay(script, 5);
			say(script, "Here it is",
				"Now what were the words...");

			String[] words = new String[]{ "Kapo!", "Klatoo!", "Klomo!" };
			int word1 = multi(script, words);
			if (word1 == -1) {
				return;
			}
			say(script, words[word1]);

			words[0] = "Verata!";
			words[1] = "Veranda!";
			words[2] = "Vactata!";
			int word2 = multi(script, words);
			if (word2 == -1) {
				return;
			}
			say(script, words[word2]);

			words = new String[]{ "Necktie!", "Nectar!", "Nicto!", "Nec-*cough*" };
			words[0] = "Necktie!";
			words[1] = "Nectar!";
			words[2] = "Nicto!";
			words[3] = "Nec-*cough*";
			int word3 = multi(script, words);
			if (word3 == -1) {
				return;
			}
			say(script, words[word3]);

			if (word1 != 1 || word2 != 0 || word3 != 2) {
				teleportPlayer(script, player);
				return;
			}

			mes(script, "You reach for the book...");
			delay(script, 5);
			mes(script, "And remove it from the shelf");
			delay(script, 5);
			give(script, ItemId.NECRONOMICON.id(), 1);
			setStage(player, STAGE_OBTAINED_NECRONOMICON);
		} else if (stage >= STAGE_OBTAINED_NECRONOMICON) {
			if (ifheld(script, ItemId.NECRONOMICON.id(), 1)) {
				mes(script, "There's nothing of interest now that you've taken the Necronomicon");
				return;
			}

			mes(script, "You search the bookcase...");
			delay(script, 5);
			mes(script, "Somehow the Necronomicon returned!");
			delay(script, 5);
			mes(script, "You reach out to take the book...");
			delay(script, 5);
			mes(script, "But wait...");
			delay(script, 5);
			mes(script, "Do you say the words again?");
			delay(script, 5);
			int option = multi(script, "Yes", "No");
			if (option == 0) {
				mes(script, "You've heard the words so many times at this point");
				mes(script, "you say them without really having to think");
				delay(script, 5);
				say(script, "Klatoo!",
					"Verata!",
					"Nicto!");
				mes(script, "You remove the book from the shelf");
				give(script, ItemId.NECRONOMICON.id(), 1);
				delay(script, 5);
				mes(script, "Good thing you said the words again");
				delay(script, 5);
				mes(script, "Better safe than sorry");
			} else if (option == 1) {
				mes(script, "You take the book from the shelf");
				give(script, ItemId.NECRONOMICON.id(), 1);
				delay(script, 5);
				mes(script, "After waiting a few seconds");
				delay(script, 5);
				mes(script, "Nothing happens");
				delay(script, 5);
				mes(script, "Looks like you didn't need to say the words again after all!");
				delay(script, 5);
				mes(script, "Good thing you didn't say them");
				mes(script, "You probably would've felt rather silly");
			}
		}
	}

	public static void reldoDialogue(Script script, Player player, Npc npc, int stage) {
		if (stage == ArmyOfObscurity.STAGE_AGREED_TO_GET_BOOK) {
			say(script, "I was told to look for a particularly evil magic book");
			npcsay(script, "An evil magical book you say?",
				"I don't think we have any books like that in my library",
				"Although there was a strange fellow",
				"who came by recently",
				"He was messing with the books in the bookcase over there",
				"and there has been a foul smell in that corner since",
				"I suspect that he may have left something there",
				"I just haven't been able to find it");
			setStage(player, ArmyOfObscurity.STAGE_TALKED_TO_RELDO);
		} else if (stage == STAGE_TALKED_TO_RELDO) {
			npcsay(script, "Did you find whatever was making that awful smell?",
				"Perhaps try checking that bookcase in the corner");
		} else if (stage == STAGE_GOT_NEW_WORD) {
			npcsay(script, "Oh you're back",
				"I honestly didn't even see you leave",
				"Did you get rid of that weird book yet?");
			say(script, "no");
		} else if (ifheld(script, ItemId.NECRONOMICON.id(), 1)) {
			npcsay(script, "Oh that smell...",
				"Thankyou for finding that, please make haste now");
		}
	}

	public static void recoverBoomstick(Script script, Player player, Npc npc) {
		npcsay(script, "Yes yes of course you did",
			"I have it",
			"Don't bother asking me how I got it",
			"Just take it back and get out of here");
		mes(script, "Father Urhney hands you the Boomstick");
		give(script, ItemId.BOOMSTICK.id(), 1);
	}

	public static void fatherUrhneyDialogue(Script script, Player player, Npc npc) {
		int stage = getStage(player);
		if (stage >= STAGE_NOT_STARTED && stage <= STAGE_ATTEMPTED_TO_TAKE_BOOK) {
			npcsay(script, "Won't you simpletons leave me alone?",
				"It's bad enough that this loudmouth braggart suddenly moved in",
				"Now he's bringing his friends!");
		} else if (stage == STAGE_TOLD_ASH_WORDS_BAD) {
			npcsay(script, "Of course I do!",
				"It's a simple enchantment-breaking spell",
				"But of course you got it wrong",
				"I'm surprised this fool even knows his own name",
				"Perhaps he hit his head when he \"travelled back to our time\"",
				"Such nonsense");
			mes(script, "You decide to interrupt Father Urhney");
			delay(script, 5);
			mes(script, "Otherwise this may go on for some time");
			delay(script, 5);
			say(script, "What's the proper magic words then?");
			mes(script, "Father Urhney looks upset at being interrupted");
			delay(script, 5);
			npcsay(script, "Well alright then you impatient baboon",
				"The first two words you were given were surprisingly correct",
				"Klatoo and Verata are indeed words that should be said",
				"But this dunderheaded villain told you \"nectar\" for the third word",
				"The actual third word is in fact",
				"Nicto!",
				"Saying those three words precisely should allow you to retrieve the book");
			setStage(player, STAGE_GOT_NEW_WORD);
		} else if (stage == STAGE_GOT_NEW_WORD) {
			npcsay(script, "What about it?",
				"I've already given you the words!",
				"Or have you forgotten them now, too?");
			mes(script, "Father Urhney lets out a huge sigh");
			delay(script, 5);
			npcsay(script, "One more time",
				"The words are",
				"Klatoo!",
				"Verata!",
				"Nicto!",
				"Now leave my home!");
		} else if (stage == STAGE_COMPLETED) {
			npcsay(script, "Finally that troublesome fellow is gone",
				"I'm not sure where he went, but at least he's not here anymore",
				"Off with you too now, shoo");
		}
	}

	private static void ashDialogue(Script script, Player player, Npc npc) {
		int option;
		int stage = getStage(player);
		switch (stage) {
			case STAGE_NOT_STARTED:
				npcsay(script, "Get inside!",
					"How did you make it past all the zombites?");

				option = multi(script, "What are \"zombites\"?",
					"There's nothing out there",
					"I'm outta here");

				if (option == -1 || option == 2) {
					return;
				}

				npcsay(script, "What are you talking about?",
					"Obviously there's evil hellspawn all over the place",
					"If we don't stop them they're gonna kill everyone!",
					"And then I'll never be able to get back home");

				option = 0;
				while (option != 2) {
					option = multi(script, "Who are you?",
						"Where are you from?",
						"Alright how can we stop the zombites?",
						"You sound insane I'm leaving");
					if (option == -1 || option == 3) {
						return;
					} else if (option == 0) {
						npcsay(script, "Name's Ash - housewares",
							"I'm the guy that's gonna save all our asses");
					} else if (option == 1) {
						npcsay(script, "I'm from a little place known as \"the future\"",
							"And I'd kinda like to get back there as soon as possible");
					}
				}

				npcsay(script, "Well, we're going to need to get our hands on a special book",
					"It's called the Necronomicon Ex-Mortis",
					"The Book of the Dead",
					"Thankfully I've got a lead on where we can find it",
					"Apparently there's a library in some lousy castle",
					"In some lousy town called \"Far-rock\" or something",
					"You should head there and take a look",
					"There's this guy named Reldo or something that can probably help you");

				option = multi(script, "Alright I'll see what I can do",
					"No way you're crazy");

				if (option == -1 || option == 1) {
					return;
				}

				npcsay(script, "Before you go you need to know one more thing",
					"In order to take the book",
					"You need to say some magic words",
					"Or at least that's what I was told",
					"The words are",
					"Klatoo!",
					"Verata!",
					"uhh...",
					"Nectar!",
					"Have fun");
				setStage(player, STAGE_AGREED_TO_GET_BOOK);
				break;
			case STAGE_AGREED_TO_GET_BOOK:
			case STAGE_TALKED_TO_RELDO:
				npcsay(script, "What are you sitting around talking to me for?",
					"Go get that book so I can get out of here!",
					"And so that you can be rid of those zombites",
					"Remember when you go to grab the book",
					"you need to say the magic words",
					"Klatoo!",
					"Varata!",
					"uhh...",
					"Nectar!",
					"Now get out of here",
					"Go bother that Reldo guy I told you about");
				break;
			case STAGE_ATTEMPTED_TO_TAKE_BOOK:
				npcsay(script, "I didn't expect to see you again",
					"Well did you get the book?");
				if (multi(script, "The words you gave me were wrong", "No not yet") != 0) {
					return;
				}

				npcsay(script, "What?",
					"That's ridiculous",
					"Look maybe I don't remember every single syllable",
					"but those are basically the words",
					"Maybe you could try-");
				setStage(player, STAGE_TOLD_ASH_WORDS_BAD);

				// If Father Urhney is busy
				if (!ifnearnpc(script, NpcId.URHNEY.id())) {
					mes(script, "Urhney suddenly looks very annoyed");
					delay(script, 5);
					mes(script, "Perhaps he has something to say");
					return;
				}

				// If we make it here, Urhney is now the interacting NPC
				npcsay(script, "You're a couple of unschooled, uneducated charlatans",
					"Neither of you know anything about getting rid of evil",
					"I guess I will have to lend my expertise");

				// Try to switch back to Ash
				if (ifnearnpc(script, NpcId.ASH.id())) {
					npcsay(script, "Well hello Mr. Fancy Pants",
						"Why don't you go talk to this guy then",
						"If he's so smart");
				}
				break;
			case STAGE_TOLD_ASH_WORDS_BAD:
				npcsay(script, "Why don't you talk to Mr. Fancy Pants over there",
					"Obviously he has something to say");
				break;
			case STAGE_GOT_NEW_WORD:
				npcsay(script, "Well you got the right word from Padre over there",
					"didn't you?",
					"See if you can get the book now");
				break;
			case STAGE_OBTAINED_NECRONOMICON:
				say(script, "I got the book");
				npcsay(script, "You made it back again?",
					"You seem to be pretty good at surviving out there",
					"So it's time for another suicide mission",
					"Now that you have the book",
					"We need one more item to get rid of these zombites",
					"Once and for all",
					"And most importantly",
					"To get me back home");

				if (multi(script, "What do we need?", "I'm done doing stuff right now") != 0) {
					return;
				}

				npcsay(script, "We need a special, ancient amulet",
					"Luckily I know where to get it");

				option = multi(script, "How do you always know where to find the things we need?",
					"Alright, where should I look?");

				if (option == -1) {
					return;
				} else if (option == 0) {
					npcsay(script, "Because I'm just that good",
						"But anyway");
				}

				npcsay(script, "Where do you go to find old stuff?",
					"That's right",
					"A museum",
					"There's a museum in that town where you found the book",
					"Go talk to the curator there",
					"That guy probably knows something");
				setStage(player, STAGE_OFF_TO_MUSEUM);
				break;
			case STAGE_OFF_TO_MUSEUM:
				npcsay(script, "Aren't you supposed to be headed off to the museum?",
					"We need that amulet");
				break;
			case STAGE_OBTAINED_AMULET:
				if (!ifheld(script, ItemId.ZOMBITE_AMULET.id(), 1)) {
					npcsay(script, "Did you get the amulet?");
					say(script, "Well I did");
					if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.ZOMBITE_AMULET.id())) {
						say(script, "But it looked so sinister i just had to try it on");
						npcsay(script, "Are you kidding me?");
						int justKidding = multi(script, "Right I'll get it off then", "Honestly i don't want to part with it");
						if (justKidding != 1) {
							return;
						} else {
							npcsay(script, "Snap out of it!!",
								"Remember what we've been fighting for");
							say(script, "... We?");
							return;
						}
					} else {
						say(script, "But I seem to have misplaced it");
						npcsay(script, "Are you kidding me?",
							"Well you'd best go find it",
							"Or I'll never get home!",
							"Oh",
							"And we won't be able to stop the zombites");
						say(script, "Where should I look?");
						npcsay(script, "Why would I know?",
							"Retrace your steps",
							"Start by talking to the museum curator or something");
					}
					return;
				}

				say(script, "I've got the amulet");

				if (!ifheld(script, ItemId.NECRONOMICON.id(), 1)) {
					npcsay(script, "Great",
						"Now just hand it to me",
						"Along with the book-");
					mes(script, "Ash pauses");
					delay(script, 5);
					npcsay(script, "You do have the book right?");
					say(script, "I did",
						"But I must have lost it at some point");
					npcsay(script, "Well you'd better go find it again!",
						"Maybe try looking where you first got it?");
					return;
				}

				npcsay(script, "Great",
					"Now we just need to say some more hocus pocus so I can go home",
					"What were those words now...",
					"Candy Salmon Robe... Nosferatu... Raising Arizona...");

				// We need Father Urhney for this next part, so if we can't grab him
				// we have to stop
				if (!ifnearnpc(script, NpcId.URHNEY.id())) {
					mes(script, "Despite being occupied...");
					delay(script, 5);
					mes(script, "Father Urhney looks like he really wants to interject");
					delay(script, 5);
					mes(script, "Perhaps you should try to talk to Ash again when Father Urhney isn't busy");
					return;
				}

				// If we make it here, Father Urhney is now the interacting NPC
				npcsay(script, "Are you at it again, you halfwitted macaque",
					"If any spellcastings and incantations are to be done around here",
					"Then let me handle it before you two send us all into the netherworld",
					"It seems that you're trying to use ancient kharidian magic",
					"I happen to have a book on the matter by one A. Al-Hazred");
				mes(script, "Father Urhney finds a book and briefly flips through the pages");
				delay(script, 5);
				npcsay(script, "Yes, here we are",
					"Place the book on the table and the amulet on top if you please");

				mes(script, "You do as father Urhney instructs");
				// The book or the amulet may be gone by the end of the talk, a deliberate deviation (design §2, U179).
				if (!ifheld(script, ItemId.NECRONOMICON.id(), 1) || !fastrsc.content.api.plugins.Functions.ifheld(player, ItemId.ZOMBITE_AMULET.id(), 1)) return;
				remove(script, ItemId.NECRONOMICON.id(), 1);
				remove(script, ItemId.ZOMBITE_AMULET.id(), 1);
				delay(script, 5);
				
				npcsay(script, "Now this should be the end of all this nonsense",
					"Kanda! Samonda Roba Areda Gyes Indy En-zeen Nos-Feratos");
				mes(script, "The ground begins to rumble");
				delay(script, 5);
				npcsay(script, "Nos-Feratos Amen-non. Ak-adeem! Razin Arozonia!");
				mes(script, "The cabin begins to shake and you hear screams from the outside");
				delay(script, 5);
				npcsay(script, "Kanda!");
				mes(script, "Everything immediately goes still");
				delay(script, 5);

				if (ifnearnpc(script, NpcId.ASH.id())) {
					// The interacting NPC is now Ash
					npcsay(script, "Hail to the king, baby");
					mes(script, "Ash is teleported away");
					delay(script, 5);
				} else {
					// The interacting NPC is not Ash
					mes(script, "Ash begins to be teleported away");
					delay(script, 5);
					mes(script, "As this happens you hear him say something");
					delay(script, 5);
					mes(script, "@yel@Ash: Hail to the king, baby");
				}

				// "Teleport" Ash
				setStage(player, STAGE_COMPLETED);
				// The "npc" will be Ash, regardless of who is the interacting NPC
				ActionSender.sendTeleBubble(player, npc.getX(), npc.getY(), false);

				// Spawn Boomstick
				setcoord(script, new Point(npc.getX(), npc.getY()));
				addobject(script, ItemId.BOOMSTICK.id(), 1, 200);

				// Spawn Bones
				int[][] boneSpawns = new int[][]{
					new int[]{120, 708},
					new int[]{118, 707},
					new int[]{116, 706},
					new int[]{114, 709},
					new int[]{111, 710},
					new int[]{112, 712},
					new int[]{112, 714},
					new int[]{116, 713},
					new int[]{118, 714},
					new int[]{120, 712},
					new int[]{121, 711}
				};

				for (int i = 0; i < boneSpawns.length; ++i) {
					setcoord(script, new Point(boneSpawns[i][0], boneSpawns[i][1]));
					addobject(script, ItemId.BONES.id(), 1, 200);
				}

				mes(script, "An odd item falls to the ground where Ash once stood");
				delay(script, 5);

				player.playerServerMessage(MessageType.QUEST, "@gre@Congratulations! You have completed Army of Obscurity!");
				break;
			case STAGE_COMPLETED:
				// Admin only dialogue, Ash is invisible now otherwise.
				npcsay(script, "Great Scott, why didn't that work?!",
					"Urhney I thought you knew what you were doing!!",
					"I'm supposed to be back to the future right now!");
				// === Trivia ===
				// * This is possibly a reference to the movie ''Back to The Future'' (1985)
				//   in which Doc's signature catchphrase was "Great Scott"
				boolean screaming = false;
				if (!ifnearnpc(script, NpcId.URHNEY.id())) {
					mes(script, "Despite being occupied...");
					delay(script, 5);
					mes(script, "Father Urhney looks like he really wants to interject");
					delay(script, 5);
					screaming = true;
					npcsay(script, "AAaaauaaugh");
				} else {
					// Urhney now
					delay(script, 2);
					npcsay(script, "I wish my mother had just spelled my name Ernie.");
					delay(script, 2);
				}
				if (ifnearnpc(script, NpcId.ASH.id()) && !screaming) {
					// The interacting NPC is now Ash
					npcsay(script, "AAaaauaaugh");
				}
				mes(script, "Ash seems very distressed and confused.");

		}
	}

	public static void burnNecronomicon(Script script, Player player) {
		mes(script, "You throw the book into the fire.");
		delay(script, 5);
		mes(script, "The book is unaffected by the flames");
		delay(script, 5);
		mes(script, "Strange.");
		delay(script, 5);
		mes(script, "You feel like that should've worked");
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.ASH.id()) {
			ashDialogue(script, player, npc);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.ASH.id();
	}

	public static int getStage(Player player) {
		return player.getCache().hasKey(CACHE_KEY) ? player.getCache().getInt(CACHE_KEY) : 0;
	}

	public static void setStage(Player player, int stage) {
		player.getCache().set(CACHE_KEY, stage);
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return compareItemsIds(item1, item2, ItemId.NECRONOMICON.id(), ItemId.ZOMBITE_AMULET.id());
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		mes(script, "It does kind of look like those would go together, eh?");
		delay(script, 3);
		mes(script, "Uhrney would know how.");
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		mes(script, "You try to read the Necronomicon...");
		delay(script, 5);
		if (player.getSkills().getLevel(Skill.HITS.id()) > 3) {
			player.getUpdateFlags().setDamage(new Damage(player, 1));
			player.getSkills().subtractLevel(Skill.HITS.id(), 1);
			mes(script, "The contents are so vile that it physically harms you");
		} else {
			mes(script, "but you cannot find the strength...");
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.NECRONOMICON.id();
	}
}
