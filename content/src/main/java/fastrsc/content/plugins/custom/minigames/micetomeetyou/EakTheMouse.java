package fastrsc.content.plugins.custom.minigames.micetomeetyou;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.MessageType;


import static fastrsc.content.api.plugins.Functions.config;
import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.plugins.custom.minigames.micetomeetyou.MiceQuestStates.*;
import static fastrsc.content.api.util.rsc.DataConversions.random;
import fastrsc.content.runtime.Script;

public class EakTheMouse implements UsePlayerTrigger, OpInvTrigger, UseNpcTrigger, UseInvTrigger, UseObjTrigger {
	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (config(script).MICE_TO_MEET_YOU_EVENT && player.getCache().hasKey("mice_to_meet_you")) {
			final int questStage = player.getCache().getInt("mice_to_meet_you");
			if (eakCanTalk(player)) {
				switch (questStage) {
					case EAK_CAN_TALK:
						mes(script, "@yel@Eak the Mouse: We should go talk to Betty in Port Sarim");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: Hopefully she can help me get into Death's house");
						break;
					case AGREED_TO_BRING_BETTY_INGREDIENTS:
						mes(script, "@yel@Eak the Mouse: We need to find those items for Betty");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: She needs 10 body runes, an eye of a newt");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: And you need to be wearing a wizard hat");
						break;
					case GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS:
						mes(script, "@yel@Eak the Mouse: It's very strange that Betty didn't even use the stuff you got her");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: We still need to learn the spell from her though");
						break;
					case EAK_IS_IMMORTAL:
						say(script, "How do you feel Eak?");
						mes(script, "@yel@Eak the Mouse: I feel so strong and vibrant");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: I am ... among the immortals now...");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: I can't feel any pain that I don't allow myself to feel...");
						delay(script, 5);
						say(script, "wow");
						mes(script, "@yel@Eak the Mouse: Let's go back to Varrock");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: I should be able to sneak into Death's house now");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: Just take me to his front door, and I'll do the rest");
						break;
					case EAK_HAS_COMPLETED_RECON:
					case EAK_HAS_TOLD_PLAYER_RECON_INFO:
						int option = multi(script, "What did you see in the house?",
							"What was that shriek?",
							"Nevermind");
						if (option == -1) return;
						if (option == 1) {
							say(script, "What was that shriek?");
							mes(script, "Eak starts to giggle");
							delay(script, 5);
							mes(script, "@yel@Eak the Mouse: Believe it or not, that was Death!");
							delay(script, 5);
							mes(script, "Eak is laughing so hard, they almost roll out of your hand");
							return;
						} else if (option == 2) {
							say(script, "Nevermind");
							return;
						}
						say(script, "what did you see in the house?");
						mes(script, "@yel@Eak the Mouse: I saw a couple of things in there");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: First thing I noticed is that it wasn't very big");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: I also saw there were a ton of pumpkins all over the floor");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: Lastly, I saw a ton of bills past due");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: If you ask me, it looks like Death is hurting for money");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: That's why he's moved into the slums");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: We should go talk to Aggie like Betty said");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: Maybe she'll have an idea on how to get rid of him");
						delay(script, 5);
						mes(script, "Eak looks sad");
						delay(script, 3);
						mes(script, "@yel@Eak the Mouse: I miss my rodent friends");
						setvar(script, "mice_to_meet_you", EAK_HAS_TOLD_PLAYER_RECON_INFO);
						break;
					case AGGIE_HAS_GIVEN_PIE:
					case SCARED_DEATH_WITH_EAK:
						if (ifheld(script, ItemId.PUMPKIN_PIE.id(), 1)) {
							mes(script, "@yel@Eak the Mouse: Let's get this pie over to Death!");
						} else {
							mes(script, "@yel@Eak the Mouse: " + player.getUsername() + "... You didn't eat the pie, did you?");
							delay(script, 4);
							mes(script, "@yel@Eak the Mouse: Now we have to go back to Aggie to get another one");
						}
						break;
					case DEATH_CONSIDERS_PUMPKIN_PIE_SIDEGIG:
						mes(script, "@yel@Eak the Mouse: Let's talk to Death and see if he's made up his mind");
						break;
					case UNLOCKED_DEATH_ISLAND:
						mes(script, "@yel@Eak the Mouse: Let's visit Death on his island");
						delay(script, 4);
						mes(script, "@yel@Eak the Mouse: We need to find out if he's stopped killing rodents");
						break;
					case COMPLETED:
						mes(script, "@yel@Eak the Mouse: That's great we were able to help Death");
						delay(script, 4);
						mes(script, "@yel@Eak the Mouse: I can't wait for all the other rodents to return");
						break;
				}
			} else {
				mes(script, "@yel@Eak the Mouse: Squeak!");
			}
		} else {
			// dialog for Eak after the event
			if (player.getCache().hasKey("mice_to_meet_you")) {
				final int questStage = player.getCache().getInt("mice_to_meet_you");
				if (eakCanTalk(player)) {
					long currentTime = player.getWorld().wallTime() / 1000;
					if (currentTime < 1641600000) { // Jan 8th 2022
						say(script, "Merry Christmas Eak!");
						mes(script, "@yel@Eak the Mouse: Merry Christmas " + player.getUsername() + "!");
						delay(script, 3);
						int menu = multi(script, "Are you excited that your mouse friends are back?",
							"Are you excited that Santa is here?");
						if (menu == 0) {
							say(script, "Are you excited that your mouse friends are back?");
							mes(script, "@yel@Eak the Mouse: I'm so relieved to have my friends back, honestly I am");
							delay(script, 5);
							mes(script, "@yel@Eak the Mouse: All that paperwork Death had to put through");
							delay(script, 5);
							mes(script, "@yel@Eak the Mouse: took a REALLY long time to be processed...!");
							delay(script, 3);
						} else if (menu == 1) {
							say(script, "Are you excited that Santa is here?");
							mes(script, "@yel@Eak the Mouse: Yes!!");
							delay(script, 5);
							if (!player.getCache().hasKey("eak_met_santa")) {
								mes(script, "@yel@Eak the Mouse: I would love to meet Santa");
								delay(script, 5);
							} else {
								mes(script, "@yel@Eak the Mouse: He said I'm a good mouse");
								delay(script, 5);
								mes(script, "Eak beams");
								delay(script, 5);
								mes(script, "@yel@Eak the Mouse: And that cheese was my favourite");
								delay(script, 5);
								mes(script, "@yel@Eak the Mouse: Christmas is MUCH better than Halloween");
								delay(script, 5);
							}
						}
					} else {
						// After Jan 8 2022
						mes(script, "@yel@Eak the Mouse: I could really go for a Pumpkin pie right now");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: Maybe with some cheese on the side...?");
						delay(script, 5);
						say(script, "I'll see about that, Eak");
					}
				} else {
					mes(script, "@yel@Eak the Mouse: Squeak!");
				}
			} else {
				mes(script, "@yel@Eak the Mouse: Squeak!");
			}
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.EAK_THE_MOUSE.id() && command.equalsIgnoreCase("talk");
	}

	@Override
	public void onUsePlayer(Script script, Player player, Player otherPlayer, Item item) {
		mes(script, "Eak the Mouse: oh come now, let's not bother them.");
	}

	@Override
	public boolean blockUsePlayer(Player player, Player otherPlayer, Item item) {
		return item.getCatalogId() == ItemId.EAK_THE_MOUSE.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		NpcInteraction interaction = NpcInteraction.NPC_TALK_TO;
		if (npc.getID() == NpcId.GERTRUDE.id()) {
			NpcInteraction.setInteractions(npc, player, interaction);
			npcsay(script, "AAAAAAAAAAAAAAAAAAAAAA");
			delay(script, 3);
			mes(script, "Both Gertrude and Eak are very startled");
			// TODO: could have more dialogue here
		} else if (npc.getID() == NpcId.RAT_LVL8.id() ||
			 npc.getID() == NpcId.RAT_WITCHES_POTION.id() ||
			 npc.getID() == NpcId.RAT_LVL13.id() ||
			 npc.getID() == NpcId.RAT_WMAZEKEY.id()) {
			if (player.getCache().hasKey("restore_friends_sidequest")) {
				int questState = player.getCache().getInt("restore_friends_sidequest");
				switch (questState) {
					case 0:
					default:
						player.getCache().store("found_friends_no_sidequest", true);
						break;
					case 1:
					case 2:
						// Eak found friends
						mes(script, "@yel@Eak the Mouse: squeak!!!");
						delay(script, 4);
						mes(script, "Eak jumps out to embrace their lost friend");
						delay(script, 4);
						mes(script, "the mice are nuzzling each other affectionately");
						delay(script, 6);
						mes(script, "after a while, Eak returns to you");
						delay(script, 4);
						mes(script, "@yel@Eak the Mouse: I'm so glad they're okay");
						delay(script, 4);
						say(script, "Me too, Eak");
						// Kept as an Integer, a deliberate deviation (design §2, U155): upstream's store keeps a Long, which
						// every getInt of the side quest throws on (Cache.java:74-76, :87-100).
						player.getCache().set("restore_friends_sidequest", 3);
						break;
					case 3:
						// Eak found friends previously
						mes(script, "Eak and their friend engage in an exchange of high pitched squeaks you can't understand.");
						delay(script, 4);
						mes(script, "They seem really excited to be talking to each other");
						break;
				}
			} else {
				mes(script, "Eak and their friend engage in an exchange of high pitched squeaks you can't understand.");
				delay(script, 4);
				mes(script, "They seem really excited to be talking to each other");
				player.getCache().store("found_friends_no_sidequest", true);
			}
		} else if (npc.getID() == NpcId.ESTER.id()) {
			NpcInteraction.setInteractions(npc, player, interaction);
			if (player.getCache().hasKey("restore_friends_sidequest")) {
				int questState = player.getCache().getInt("restore_friends_sidequest");
				switch (questState) {
					case 0:
					default:
						npcsay(script, "Have you talked to Death about your friends yet?");
						mes(script, "@yel@Eak the Mouse: not yet");
						return;
					case 1:
						npcsay(script, "Have you talked to Death about your friends yet?");
						mes(script, "@yel@Eak the Mouse: Yes!");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: He says they should be back soon");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: and it just takes time for paperwork to go through...");
						delay(script, 5);
						if (!config(script).MICE_TO_MEET_YOU_EVENT) {
							mes(script, "@yel@Eak the Mouse: It's been a while since then. I wonder if there's been any movement on that paperwork...?");
						}
						return;
					case 2:
						npcsay(script, "Have you talked to Death about your friends yet?");
						mes(script, "@yel@Eak the Mouse: Yes!");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: He says they should be back and I had ought to go looking for them");
						delay(script, 5);
						npcsay(script, "Well I hope you find them soon then");
						return;
					case 3:
						npcsay(script, "Have you talked to Death about your friends yet?");
						mes(script, "@yel@Eak the Mouse: Yes!");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: And there was paperwork involved and time and waiting");
						delay(script, 5);
						mes(script, "@yel@Eak the Mouse: But they're back and I'm so glad.");
						return;
				}
			} else {
				npcsay(script, "what a cute mousey");
				npcsay(script, "do you have any wisdom, o mousey?");

				if (eakCanTalk(player)) {
					mes(script, "@yel@Eak the Mouse: After all my rat and mouse friends were killed");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: It took me quite a while to rebuild my sanity again");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: You can be going along in life");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: and then something can come along and just kind of destroy you");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: shatter your very foundation.");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: And it's through no fault of your own, but life has a habit of doing that.");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: But the other thing I can share is that,");
					delay(script, 4);
					mes(script, "@yel@Eak the Mouse: you can recover from that. There is a tomorrow.");
					delay(script, 7);
					npcsay(script, "That is a really heavy and deep wisdom.");
					if (!player.getCache().hasKey("found_friends_no_sidequest")) {
						if (player.getCache().getInt("mice_to_meet_you") == UNLOCKED_DEATH_ISLAND ||
							player.getCache().getInt("mice_to_meet_you") == COMPLETED) {
							npcsay(script, "I bet if you talk to death, he could restore your friends");
							mes(script, "@yel@Eak the Mouse: I may try that, thankyou");
							// Kept as an Integer, a deliberate deviation (design §2, U155): upstream's store keeps a Long,
							// which every getInt of the side quest throws on (Cache.java:74-76, :87-100).
							player.getCache().set("restore_friends_sidequest", 0);
						}
					} else {
						npcsay(script, "The healing process was undoubtedly aided by the return of your friends");
						mes(script, "@yel@Eak the Mouse: Undoubtedly.");
						delay(script, 4);
						mes(script, "@yel@Eak the Mouse: But they're back and I'm so glad.");
					}
				} else {
					mes(script, "@yel@Eak the Mouse: squeak");
				}
				return;
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return item.getCatalogId() == ItemId.EAK_THE_MOUSE.id();
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (item1.getCatalogId() == item2.getCatalogId()) {
			mes(script, "The two Eaks engage each other in excited conversation.");
			delay(script, 3);
			mes(script, "They're speaking in high pitched squeaks you can't understand");
			return;
		}

		if (player.getCache().hasKey("mice_to_meet_you")) {
			if (!eakCanTalk(player)) {
				mes(script, "Eak the Mouse: Squeek");
				return;
			}
		}

		Item theOtherItem;
		if (item1.getCatalogId() == ItemId.EAK_THE_MOUSE.id()) {
			theOtherItem = item2;
		} else {
			theOtherItem = item1;
		}

		switch(ItemId.getById(theOtherItem.getCatalogId())) {
			case COINS:
				mes(script, "Eak the Mouse: Oh come now " + player.getUsername() + ", ... you don't have to pay me to be your friend!!");
				break;
			case BOOTS:
				mes(script, "Eak crawls into the boot.");
				delay(script, 3);
				mes(script, "They look really happy inside");
				break;
			case CABBAGE:
				mes(script, "Eak the Mouse: Gross! You really shouldn't pick that stuff you know.");
				break;
			case EGG:
				mes(script, "Eak the Mouse: Thankyou " + player.getUsername() + ", I will keep it warm and maybe it will hatch.");
				delay(script, 3);
				mes(script, "Eak wraps their body around the egg.");
				break;
			case BUCKET:
				mes(script, "Eak jumps into the bucket.");
				delay(script, 3);
				mes(script, "They look really happy inside");
				break;
			case MILK:
				mes(script, "Eak dives into the milk.");
				delay(script, 3);
				mes(script, "Eak the Mouse: Wonderful, a Milk bath. @cya@:-)");
				delay(script, 3);
				mes(script, "Eak the Mouse: Aahh, I feel so refreshed.");
				delay(script, 3);
				mes(script, "Eak the Mouse: Uhm, hopefully you can still use the milk haha.");
				break;
			case BUCKET_OF_WATER:
				mes(script, "Eak dives into the bucket.");
				delay(script, 3);
				mes(script, "Eak the Mouse: I needed a bath, thanks!");
				delay(script, 3);
				mes(script, "Eak the Mouse: Uhm, hopefully you can still use the water haha.");
				break;
			case SPINACH_ROLL:
				mes(script, "Eak the Mouse: Woah, where'd you get this?");
				delay(script, 3);
				mes(script, "Eak the Mouse: It looks super rare");
				delay(script, 3);
				mes(script, "@yel@" + player.getUsername() + ": It's actually not that rare");
				delay(script, 3);
				mes(script, "Eak the Mouse: Could I try a bite?");
				int spinachRollForEak = multi(script,  "Sure",
					"Ehmm... well, maybe it *is* kiiind of rare...");
				if (spinachRollForEak == 0) { // give Eak spinach roll
					mes(script, "@yel@" + player.getUsername() + ": Sure");
					delay(script, 3);
					if (player.getCarriedItems().hasCatalogID(ItemId.SPINACH_ROLL.id())) {
						if (player.getCarriedItems().remove(new Item(ItemId.SPINACH_ROLL.id())) > -1) {
							mes(script, "Eak eats the Spinach Roll...");
							delay(script, 3);
							mes(script, "Eak the Mouse: Wow, I feel so strong!!");
							delay(script, 3);
							mes(script, "Eak the Mouse: Thankyou " + player.getUsername() + "!");
							delay(script, 3);
							mes(script, "Eak the Mouse: It's a little weird tasting, but I feel so vibrant and healthy now");
							break;
						}
					}
					mes(script, "@yel@" + player.getUsername() + ": ...errr, is what I WOULD have said... but somehow my spinach roll went missing.");
					delay(script, 3);
					mes(script, "Eak the Mouse: Why did this happen!!!");
				} else {
					mes(script, "@yel@" + player.getUsername() + ": Ehmm... well, maybe it *is* kiiind of rare...");
					delay(script, 3);
					mes(script, "Eak the Mouse: I knew it!!");
				}
				break;
			case BRONZE_DAGGER:
			case IRON_DAGGER:
			case STEEL_DAGGER:
			case MITHRIL_DAGGER:
			case ADAMANTITE_DAGGER:
			case RUNE_DAGGER:
			case DRAGON_DAGGER:
				mes(script, "You give Eak the Dagger");
				delay(script, 3);
				mes(script, "They hold it in their mouth and give you a fierce look");
				delay(script, 3);
				mes(script, "It looks like Eak is ready to mess up some bad guys!");
				break;
			case POT:
				mes(script, "Eak jumps into the pot.");
				delay(script, 3);
				mes(script, "They look really happy inside");
				break;
			case POT_OF_FLOUR:
				mes(script, "Eak jumps into the pot of flour.");
				delay(script, 3);
				mes(script, "Eak hops out and runs around in circles around you");
				delay(script, 3);
				mes(script, "Eak the Mouse: Look, I'm leaving paw prints!!");
				delay(script, 3);
				mes(script, "@yel@" + player.getUsername() + ": Very cool, Eak");
				break;
			case BREAD:
				mes(script, "Eak takes a small nibble of the bread.");
				delay(script, 3);
				mes(script, "Eak the Mouse: I always liked this stuff, thankyou.");
				break;
			case GRAPES:
				if (player.getCache().hasKey("eak_eaten_grapes")) {
					// Player has given Eak Grapes before
					mes(script, "Eak takes a grape off the bunch and bites in");
					delay(script, 3);
					switch (random(script, 0,5)) {
						case 0:
							mes(script, "Eak the Mouse: This grape is grape. I mean grape. I mean Great.");
							delay(script, 3);
							mes(script, "Eak the Mouse: The grape is great. Uhmm, thanks");
							break;
						case 1:
							mes(script, "Eak the Mouse: I grapely appreciate this, thankyou");
							break;
						case 2:
						default:
							mes(script, "Eak the Mouse: I like grapes a lot. thankyou.");
							break;
						case 3:
						case 4:
							mes(script, "Eak the Mouse: I feel lucky that we are friends. Thank you.");
							break;
					}
				} else {
					// Eak has never had grapes!
					mes(script, "Eak sniffs the grapes");
					delay(script, 3);
					mes(script, "Eak the Mouse: Is this food? it doesn't really smell like anything.");
					delay(script, 3);
					mes(script, "@yel@" + player.getUsername() + ": They're grapes! You have to bite through the skin, then it's really sweet");
					delay(script, 3);
					mes(script, "Eak the Mouse: Okay...");
					delay(script, 3);
					player.getCache().store("eak_eaten_grapes", true);
					mes(script, "Eak holds one of the grapes with their paws and bites in");
					delay(script, 3);
					mes(script, "Eak the Mouse: Oh!!! it's actually really good!!");
					delay(script, 3);
					mes(script, "Eak the Mouse: Yes. I like grapes. Thankyou for sharing.");
				}
				break;
			case WOOL:
				mes(script, "Eak the Mouse: This could make for some lovely bedding. Thankyou");
				break;
			case FISH_FOOD:
			case POISONED_FISH_FOOD:
				mes(script, "Eak the Mouse: Uhm, I'm not a fish so I think I don't need this...");
				break;
			case CHEESE:
				mes(script, "Eak is super stoked");
				delay(script, 3);
				mes(script, "Eak the Mouse: A cheese? For me?");
				delay(script, 2);
				int cheeseForEak = multi(script, "Yes Eak, cheese for you.",
					"My mistake, i need that cheese");
				if (cheeseForEak == 0) { // give Eak cheese
					mes(script, "@yel@" + player.getUsername() + ": Yes Eak, cheese for you.");
					delay(script, 3);
					mes(script, "Eak squeaks excitedly and their eyes are filled with joy");
					delay(script, 3);
					if (player.getCarriedItems().hasCatalogID(ItemId.CHEESE.id())) {
						if (player.getCarriedItems().remove(new Item(ItemId.CHEESE.id())) > -1) {
							mes(script, "They eat the entire cheese in one bite");
							delay(script, 3);
							mes(script, "Eak the Mouse: What?... isn't that how you eat too?");
							break;
						}
					}
					mes(script, "@yel@" + player.getUsername() + ": uhm, actually... where did my cheese go... oh no...");
					delay(script, 3);
					mes(script, "Eak the Mouse: Why did this happen!!!");
				} else {
					mes(script, "@yel@" + player.getUsername() + ": My mistake, i need that cheese");
					delay(script, 3);
					mes(script, "Eak the Mouse: oh... ok...");
				}
				break;
			case TINDERBOX:
				mes(script, "Eak the Mouse: I think you should put me down before you try to light me on fire.");
				delay(script, 3);
				mes(script, "@yel@" + player.getUsername() + ": What? I would never?");
				delay(script, 3);
				mes(script, "Eak the Mouse: Well I don't know what else you'd put that thing near me for.");
				delay(script, 3);
				mes(script, "Eak the Mouse: I certainly don't want to live in it.");
				break;
			case PUMPKIN_PIE:
			case HALF_A_PUMPKIN_PIE:
				mes(script, "Eak jumps into the pie");
				delay(script, 3);
				mes(script, "and eats a little bit");
				delay(script, 3);
				mes(script, "Eak the Mouse: This is actually really good stuff!");
				break;
			case WHITE_PUMPKIN_PIE:
			case HALF_A_WHITE_PUMPKIN_PIE:
				mes(script, "Eak jumps into the pie");
				delay(script, 3);
				mes(script, "and eats a little bit");
				delay(script, 3);
				mes(script, "Eak the Mouse: It's just as tasty as orange pumpkin pie");
				delay(script, 3);
				mes(script, "Eak the Mouse: but a bit less appetizing looking...!!");
				break;
			default:
				mes(script, "Eak the Mouse: wow thanks, but i have no idea what to do with this.");
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return item1.getCatalogId() == ItemId.EAK_THE_MOUSE.id() || item2.getCatalogId() == ItemId.EAK_THE_MOUSE.id();
	}

	@Override
	public void onUseObj(Script script, Player player, GroundItem item, Item myItem) {
		// Player has used Tinderbox on GroundItem Eak the Mouse...
		mes(script, "Are you sure you want to do that?");
		int lastChanceToNotBeTerrible = multi(script, "Yes",
			"omg no of course i don't jeez what was I thinking");
		if (lastChanceToNotBeTerrible == 0) {
			Functions.thinkbubble(script, new Item(ItemId.TINDERBOX.id()));
			player.playerServerMessage(MessageType.QUEST, "You attempt to light Eak the Mouse on fire");
			delay(script, 3);
			player.playerServerMessage(MessageType.QUEST, "Eak is very upset, but manages to run away when they see what you're doing");
			delay(script, 3);
			player.getCache().store("terrible_person_burn_eak", true);
			player.playerServerMessage(MessageType.QUEST, "You are a terrible person.");
			item.remove(); // Eak runs away safely
		} else {
			if (eakCanTalk(player)) {
				mes(script, "Eak the Mouse: Hey!! I'm down here!! you accidentally dropped me!");
				delay(script, 3);
				mes(script, "Eak the Mouse: ... stop looking at me weird and pick me up!!");
			} else {
				mes(script, "Eak looks up at you concerned");
				delay(script, 3);
				mes(script, "@yel@Eak the Mouse: squeak...!");
			}
		}
	}

	@Override
	public boolean blockUseObj(Player player, GroundItem item, Item myItem) {
		return item.getID() == ItemId.EAK_THE_MOUSE.id() && myItem.getCatalogId() == ItemId.TINDERBOX.id();
	}

	public static boolean eakCanTalk(Player player) {
		final int questStage = player.getCache().getInt("mice_to_meet_you");
		return questStage >= EAK_CAN_TALK || questStage == COMPLETED;
	}
}
