package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseBoundTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class PrinceAliRescue implements QuestInterface, OpBoundTrigger,
	UseNpcTrigger,
	TalkNpcTrigger,
	UseBoundTrigger {

	@Override
	public int getQuestId() {
		return Quests.PRINCE_ALI_RESCUE;
	}

	@Override
	public String getQuestName() {
		return "Prince Ali rescue";
	}

	@Override
	public int getQuestPoints() {
		return Quest.PRINCE_ALI_RESCUE.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, final Player player) {
		// The coins, their line and the completion in one tick, a deliberate deviation (design §2, U216); upstream
		// waits 3 between the line and the coins (PrinceAliRescue.java:53, :58).
		if (player.getCache().hasKey("pre_paid")) {
			give(player, ItemId.COINS.id(), 620);
			mes(script, "The chancellor pays you 620 coins");
			player.getCache().remove("pre_paid");
		} else {
			give(player, ItemId.COINS.id(), 700);
			mes(script, "The chancellor pays you 700 coins");
		}
		player.message("You have completed the quest of the Prince of Al Kharid");
		final QuestReward reward = Quest.PRINCE_ALI_RESCUE.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	@Override
	public boolean blockUseNpc(final Player player, final Npc npc,
							   final Item item) {
		return npc.getID() == NpcId.LADY_KELI.id() && item.getCatalogId() == ItemId.ROPE.id();
	}

	@Override
	public boolean blockUseBound(final Player player, final GameObject obj,
								 final Item item) {
		return obj.getID() == 45 && obj.getY() == 640 && item.getCatalogId() == ItemId.BRONZE_KEY.id();
	}

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		// AGGIE -> separate file
		// NED -> separate file
		return DataConversions.inArray(new int[] {NpcId.LADY_KELI.id(), NpcId.HASSAN.id(), NpcId.OSMAN.id(),
				NpcId.JOE.id(),  NpcId.LEELA.id(), NpcId.PRINCE_ALI.id(), NpcId.JAILGUARD.id()}, n.getID());
	}

	@Override
	public boolean blockOpBound(final Player player, final GameObject obj,
								final Integer click) {
		return obj.getID() == 45 && obj.getY() == 640;
	}

	private void hassanDialogue(Script script, final Player player, final Npc n) {
		switch (player.getQuestStage(this)) {
			case 0:
				npcsay(script, player, n,
					"Greetings. I am Hassan, Chancellor to the Emir of Al Kharid");
				final int choice = multi(script, player, n, false, //do not send over
					"Can I help you? You must need some help here in the desert.",
					"Its just too hot here. How can you stand it?",
					"Do you mind if I just kill your Warriors?");
				if (choice == 0) {
					say(script, player, n, "Can I help you? You must need some help here in the desert.");
					npcsay(script, player, n, "I need the services of someone, yes.",
						"If you are interested, see the spymaster, Osman",
						"I manage the finances here. come to me when you need payment");
					player.updateQuestStage(this, 1); // yepp
				} else if (choice == 1) {
					say(script, player, n, "Its just too hot here. How can you stand it?");
					npcsay(script, player, n,
						"We manage, in our humble way. We are a wealthy town",
						"And we have water. It cures many thirsts");
					player.message("The chancellor hands you some water");
					give(player, ItemId.BUCKET_OF_WATER.id(), 1);
				} else if (choice == 2) {
					say(script, player, n, "Do you mind if I just kill your warriors?");
					npcsay(script, player,
						n,
						"You are welcome. They are not expensive.",
						"We have them here to stop the elite guard being bothered",
						"They are a little harder to kill.");
				}
				break;
			case 1:
				npcsay(script, player, n, "Have you found the spymaster, Osman, Yet?",
					"You cannot proceed in your task without reporting to him");
				break;
			case 2:
				if (!player.getCache().hasKey("key_made")) {
					npcsay(script, player, n, "I understand the Spymaster has hired you",
						"I will pay the reward only when the Prince is rescued",
						"I can pay some expenses once the spymaster approves it");
				} else {
					if (!player.getCache().hasKey("pre_paid")) {
						npcsay(script, player, n, "You have proved your services useful to us",
							"Here is 80 coins for the work you have already done");
						mes(script, "The chancellor hands you 80 coins");
						delay(script, 3);
						give(player, ItemId.COINS.id(), 80);
						player.getCache().store("pre_paid", true);

					} else {
						npcsay(script, player, n, "Hello again adventurer",
							"You have received payment for your tasks so far",
							"No more will be paid until the Prince is rescued");
					}
				}
				break;

			case 3:
				if (player.getCache().hasKey("key_made")) {
					player.getCache().remove("key_made");
				}
				if (player.getCache().hasKey("pre_paid")) {
					npcsay(script, player,
						n,
						"You have the eternal gratitude of the Emir for rescuing his son",
						"I am authorised to pay you 700 coins",
						"80 was put aside for the key. that leaves 620");
				} else {
					npcsay(script, player,
						n,
						"You have the eternal gratitude of the Emir for rescuing his son",
						"I am authorised to pay you 700 coins");
				}
				player.sendQuestComplete(script, getQuestId());
				break;
			case -1:
				npcsay(script, player, n, "You are a friend of the town of Al Kharid",
					"If we have more tasks to complete, we will ask you.",
					"Please, keep in contact. Good employees are not easy to find");
				break;
		}
	}

	private void jailGuardDialogue(Script script, final Player player, final Npc n) {
		say(script, player, n, "Hi, who are you guarding here?");
		npcsay(script, player, n, "Can't say, all very secret. you should get out of here",
			"I am not supposed to talk while I guard");
		final int choice = multi(script, player, n,
			"Hey, chill out, I won't cause you trouble",
			"I had better leave, I don't want trouble");
		if (choice == 0) {
			say(script, player, n, "I was just wondering what you do to relax");
			npcsay(script, player, n,
				"You never relax with these people, but its a good career for a young man");
		} else if (choice == 1) {
			npcsay(script, player,
				n,
				"Thanks I appreciate that",
				"Talking on duty can be punishable by having your mouth stitched up",
				"These are tough people, no mistake");
		}
	}

	private void joeDialogue(Script script, final Player player, final Npc n, final int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
					npcsay(script, player, n, "Hi, I'm Joe, door guard for Lady Keli");
					say(script, player, n, "Hi, who are you guarding here?");
					npcsay(script, player,
						n,
						"Can't say, all very secret. you should get out of here",
						"I am not supposed to talk while I guard");
					final int choice = multi(script, player, n, false, //do not send over
						"Hey, chill out, I won't cause you trouble",
						"Tell me about the life of a guard",
						"What did you want to be when you were a boy",
						"I had better leave, I don't want trouble");
					if (choice == 0) {
						say(script, player, n, "Hey, chill out, I won't cause you trouble");
						joeDialogue(script, player, n, Joe.CHILL);
					} else if (choice == 1) {
						say(script, player, n, "Tell me about the life of a guard");
						joeDialogue(script, player, n, Joe.LIFE);
					} else if (choice == 2) {
						say(script, player, n, "What did you want to be when you were a boy?");
						joeDialogue(script, player, n, Joe.BOY);
					} else if (choice == 3) {
						say(script, player, n, "I had better leave, I don't want trouble");
						joeDialogue(script, player, n, Joe.BETTERLEAVE);
					}
					break;
				case 2:
					if (player.getCache().hasKey("joe_is_drunk")) {
						npcsay(script, player, n, "Halt. Who goes there?");
						say(script, player, n,
							"Hello friend, i am just rescuing the prince, is that ok?");
						npcsay(script, player, n,
							"Thatsh a funny joke. You are lucky i am shober",
							"Go in peace, friend");
						return;
					}
					npcsay(script, player, n, "Hi, I'm Joe, door guard for Lady Keli");
					say(script, player, n, "Hi, who are you guarding here?");
					npcsay(script, player,
						n,
						"Can't say, all very secret, you should get out of here",
						"I am not supposed to talk while I guard");
					final int menu2 = multi(script, player, n, false, //do not send over
						"I have some beer here, fancy one?",
						"Tell me about the life of a guard",
						"What did you want to be when you were a boy",
						"I had better leave, I don't want trouble");
					if (menu2 == 0) {
						say(script, player, n, "I have some beer here, fancy one?");
						joeDialogue(script, player, n, Joe.BEER);
					} else if (menu2 == 1) {
						say(script, player, n, "Tell me about the life of a guard");
						joeDialogue(script, player, n, Joe.LIFE);
					} else if (menu2 == 2) {
						say(script, player, n, "What did you want to be when you were a boy?");
						joeDialogue(script, player, n, Joe.BOY);
					} else if (menu2 == 3) {
						say(script, player, n, "I had better leave, I don't want trouble");
						joeDialogue(script, player, n, Joe.BETTERLEAVE);
					}
					break;
				case 3:
				case -1:
					npcsay(script, player, n, "Halt. Who goes there? Friend or foe?");
					say(script, player, n,
						"Hi friend, I am just checking out things here");
					npcsay(script, player, n, "The Prince got away, I am in trouble",
						"I better not talk to you, they are not sure I was drunk");
					say(script, player, n,
						"I won't say anything, your secret is safe with me");
					break;
			}
			return;
		}
		switch (cID) {
			case Joe.BEER:
				if (player.getCarriedItems().getInventory().countId(ItemId.BEER.id()) == 0) {
					npcsay(script, player, n,
						"Ah, that would be lovely, just one now, just to wet my throat");
					say(script, player, n,
						"Of course, it must be tough being here without a drink", "Oh dear seems like I don't have any beer");

				} else if ((player.getCarriedItems().getInventory().countId(ItemId.BEER.id()) >= 1 && player.getCarriedItems().getInventory().countId(ItemId.BEER.id()) <= 2)) {
					npcsay(script, player, n,
						"Ah, that would be lovely, just one now, just to wet my throat");
					say(script, player, n,
						"Of course, it must be tough being here without a drink");
					mes(script, "You hand a beer to the guard, he drinks it in seconds");
					delay(script, 3);
					var _ = player.getCarriedItems().remove(new Item(ItemId.BEER.id()));

					npcsay(script, player, n, "Thas was perfect, i cant thank you enough");
					say(script, player, n, "How are you? still ok. Not too drunk?");
					npcsay(script, player, n, "No, I don't get drunk with only one drink",
						"You would need a few to do that, but thanks for the beer");
				} else if (player.getCarriedItems().getInventory().countId(ItemId.BEER.id()) >= 3) {
					npcsay(script, player, n,
						"Ah, that would be lovely, just one now, just to wet my throat");
					// "must", as the recordings show, where upstream's line says "might" (PrinceAliRescue.java:300),
					// a deliberate deviation (design §2, U223).
					say(script, player, n,
						"Of course, it must be tough being here without a drink");
					// Each hand-over's beers taken with its lines and Joe's answer in the same tick,
					// a deliberate deviation (design §2, U216); upstream waits 3 after each hand-over's line
					// (PrinceAliRescue.java:302, :310, :315). The beers may be gone by the end of the talk, the one
					// given first coming back, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.BEER.id())) == -1) return; //takes 2 more after dialogue
					mes(script, "You hand a beer to the guard, he drinks it in seconds");
					npcsay(script, player, n, "Thas was perfect, i cant thank you enough");
					say(script, player, n, "Would you care for another, my friend?");
					npcsay(script, player, n, "I better not, I don't want to be drunk on duty");
					say(script, player, n,
						"Here, just keep these for later, I hate to see a thirsty guard");
					// The two beers are taken whole or the first comes back.
					if (!ifheld(player, ItemId.BEER.id(), 2)) {
						give(player, ItemId.BEER.id(), 1);
						return;
					}
					for (int i = 0; i < 2; i++) {
						var _ = player.getCarriedItems().remove(new Item(ItemId.BEER.id()));
					}
					mes(script, "You hand two more beers to the guard");
					mes(script, "he takes a sip of one, and then he drinks them both");
					npcsay(script, player,
						n,
						"Franksh, that wash just what I need to shtay on guard",
						"No more beersh, i don't want to get drunk");
					player.message("The guard is drunk, and no longer a problem");
					delay(script, 4);
					player.getCache().store("joe_is_drunk", true);
				}
				break;
			case Joe.CHILL:
				say(script, player, n, "I was just wondering what you do to relax");
				npcsay(script, player,
					n,
					"You never relax with these people, but its a good career for a young man",
					"And some of the shouting I rather like",
					"RESISTANCE IS USELESS!");
				final int choice = multi(script, player, n,
					"So what do you buy with these great wages?",
					"Tell me about the life of a guard",
					"Would you be interested in making a little more money?",
					"I had better leave, I don't want trouble");
				if (choice == 0) {
					joeDialogue(script, player, n, Joe.BUYWITH);
				} else if (choice == 1) {
					joeDialogue(script, player, n, Joe.LIFE);
				} else if (choice == 2) {
					joeDialogue(script, player, n, Joe.MOREMONEY);
				} else if (choice == 3) {
					joeDialogue(script, player, n, Joe.BETTERLEAVE);
				}
				break;
			case Joe.BUYWITH:
				npcsay(script, player,
					n,
					"Really, after working here, theres only time for a drink or three",
					"All us guards go to the same bar, And drink ourselves stupid",
					"Its what I enjoy these days, that fade into unconciousness",
					"I can't resist the sight of a really cold beer");
				final int choice1 = multi(script, player, n, false, //do not send over
					"Tell me about the life of a guard",
					"What did you want to be when you were a boy",
					"I had better leave, I don't want trouble");
				if (choice1 == 0) {
					say(script, player, n, "Tell me about the life of a guard");
					joeDialogue(script, player, n, Joe.LIFE);
				} else if (choice1 == 1) {
					say(script, player, n, "What did you want to be when you were a boy?");
					joeDialogue(script, player, n, Joe.BOY);
				} else if (choice1 == 2) {
					say(script, player, n, "I had better leave, I don't want trouble");
					joeDialogue(script, player, n, Joe.BETTERLEAVE);
				}
				break;
			case Joe.MOREMONEY:
				npcsay(script, player, n, "WHAT! are you trying to bribe me?",
					"I may not be a great guard, but I am loyal",
					"How DARE you try to bribe me!");
				say(script, player, n,
					"No,no, you got the wrong idea, totally",
					"I just wondered if you wanted some part-time bodyguard work");
				npcsay(script, player, n, "Oh. sorry. no, I don't need money",
					"As long as you were not offering me a bribe");
				final int choice11 = multi(script, player, n, false, //do not send over
					"Tell me about the life of a guard",
					"What did you want to be when you were a boy",
					"I had better leave, I don't want trouble");
				if (choice11 == 0) {
					say(script, player, n, "Tell me about the life of a guard");
					joeDialogue(script, player, n, Joe.LIFE);
				} else if (choice11 == 1) {
					say(script, player, n, "What did you want to be when you were a boy?");
					joeDialogue(script, player, n, Joe.BOY);
				} else if (choice11 == 2) {
					say(script, player, n, "I had better leave, I don't want trouble");
					joeDialogue(script, player, n, Joe.BETTERLEAVE);
				}
				break;
			case Joe.LIFE:
				npcsay(script, player,
					n,
					"Well, the hours are good.....",
					".... But most of those hours are a drag",
					"If only I had spent more time in Knight school when I was a young boy",
					"Maybe I wouldn't be here now, scared of Keli");
				final int choice2 = multi(script, player, n, false, //do not send over
					"Hey chill out, I won't cause you trouble",
					"What did you want to be when you were a boy",
					"I had better leave, I don't want trouble");
				if (choice2 == 0) {
					say(script, player, n, "Hey chill out, I won't cause you trouble");
					joeDialogue(script, player, n, Joe.CHILL);
				} else if (choice2 == 1) {
					say(script, player, n, "What did you want to be when you were a boy?");
					joeDialogue(script, player, n, Joe.BOY);
				} else if (choice2 == 2) {
					say(script, player, n, "I had better leave, I don't want trouble");
					joeDialogue(script, player, n, Joe.BETTERLEAVE);
				}
				break;
			case Joe.BOY:
				npcsay(script, player,
					n,
					"Well, I loved to sit by the lake, with my toes in the water",
					"And shoot the fish with my bow and arrow");
				say(script, player, n, "That was a strange hobby for a little boy");
				npcsay(script, player,
					n,
					"It kept us from goblin hunting, which was what most boys did",
					"What are you here for?");
				final int choice3 = multi(script, player, n, false, //do not send over
					"Chill out, I won't cause you trouble",
					"Tell me about the life of a guard",
					"I had better leave, I don't want trouble");
				if (choice3 == 0) {
					say(script, player, n, "Hey, chill out, I won't cause you trouble");
					joeDialogue(script, player, n, Joe.CHILL);
				} else if (choice3 == 1) {
					say(script, player, n, "Tell me about the life of a guard");
					joeDialogue(script, player, n, Joe.LIFE);
				} else if (choice3 == 2) {
					say(script, player, n, "I had better leave, I don't want trouble");
					joeDialogue(script, player, n, Joe.BETTERLEAVE);
				}
				break;
			case Joe.BETTERLEAVE:
				npcsay(script, player,
					n,
					"Thanks I appreciate that",
					"Talking on duty can be punishable by having your mouth stitched up",
					"These are tough people, no mistake");
				break;
		}
	}

	private void keliDialogue(Script script, final Player player, final Npc n, final int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
				case 2:
					say(script, player, n, "Are you the famous Lady Keli?",
						"Leader of the toughest gang of mercenary killers around?");
					npcsay(script, player, n, "I am Keli, you have heard of me then");
					final int choice = multi(
					script, 	player,
						n,
						"Heard of you? you are famous in Runescape!",
						"I have heard a little, but I think Katrine is tougher",
						"I have heard rumours that you kill people",
						"No I have never really heard of you");
					if (choice == 0) {
						keliDialogue(script, player, n, Keli.FAMOUS);
					} else if (choice == 1) {
						keliDialogue(script, player, n, Keli.KATRINE);
					} else if (choice == 2) {
						keliDialogue(script, player, n, Keli.KILLPEOPLE);
					} else if (choice == 3) {
						keliDialogue(script, player, n, Keli.NEVERHEARD);
					}
					break;
				case 3:
				case -1:
					npcsay(script, player, n, "You tricked me, and tied me up",
						"You should not stay here if you want to remain alive",
						"Guards! Guards! Kill this stranger");
					break;
			}
		}
		switch (cID) {
			case Keli.FAMOUS:
				npcsay(script, player,
					n,
					"Thats very kind of you to say. Reputations are not easily earnt",
					"I have managed to succeed where many fail");
				final int choice = multi(script, player, n,
					"I think Katrine is still tougher",
					"What is your latest plan then?",
					"You must have trained a lot for this work",
					"I should not disturb someone as tough as you");
				if (choice == 0) {
					keliDialogue(script, player, n, Keli.KATRINE);
				} else if (choice == 1) {
					keliDialogue(script, player, n, Keli.PLAN);
				} else if (choice == 2) {
					keliDialogue(script, player, n, Keli.TRAINED);
				} else if (choice == 3) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.KATRINE:
				npcsay(script, player, n, "Well you can think that all you like",
					"I know those blackarm cowards dare not leave the city",
					"Out here, I am toughest. You can tell them that!",
					"Now get out of my sight, before I call my guards");
				break;
			case Keli.NOT_DISTURB:
				npcsay(script, player, n, "I need to do a lot of work, goodbye",
					"When you get a little tougher, maybe I will give you a job");
				break;
			case Keli.PLAN:
				say(script, player, n, "Of course, you need not go into specific details");
				npcsay(script, player,
					n,
					"Well, I can tell you, I have a valuable prisoner here in my cells",
					"I can expect a high reward to be paid very soon for this guy",
					"I can't tell you who he is, but he is a lot colder now");
				final int choice2 = multi(script, player, n,
					"Ah, I see. You must have been very skilful",
					"Thats great, are you sure they will pay?",
					"Can you be sure they will not try to get him out?",
					"I should not disturb someone as tough as you");
				if (choice2 == 0) {
					keliDialogue(script, player, n, Keli.SKILLFUL);
				} else if (choice2 == 1) {
					keliDialogue(script, player, n, Keli.GREAT);
				} else if (choice2 == 2) {
					keliDialogue(script, player, n, Keli.BESURE);
				} else if (choice2 == 3) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.SKILLFUL:
				npcsay(script, player,
					n,
					"Yes, I did most of the work, we had to grab the Pr...",
					"er, we had to grab him under cover of ten of his bodyguards",
					"It was a stronke of genius");
				final int choice3 = multi(script, player, n,
					"Are you sure they will pay?",
					"Can you be sure they will not try to get him out?",
					"I should not disturb someone as tough as you");
				if (choice3 == 0) {
					keliDialogue(script, player, n, Keli.GREAT);
				} else if (choice3 == 1) {
					keliDialogue(script, player, n, Keli.BESURE);
				} else if (choice3 == 2) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.GREAT:
				npcsay(script, player, n,
					"They will pay, or we will cut his hair off and send it to them");
				say(script, player, n,
					"Don't you think that something tougher, maybe cut his finger off?");
				npcsay(script, player, n,
					"Thats a good idea, I could use talented people like you",
					"I may call on you if I need work doing");
				final int choice4 = multi(script, player, n,
					"You must have been very skilful",
					"Can you be sure they will not try to get him out?",
					"I should not disturb someone as tough as you");
				if (choice4 == 0) {
					keliDialogue(script, player, n, Keli.SKILLFUL);
				} else if (choice4 == 1) {
					keliDialogue(script, player, n, Keli.BESURE);
				} else if (choice4 == 2) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.BESURE:
				npcsay(script, player, n, "There is no way to release him",
					"The only key to the door is on a chain around my neck",
					"And the locksmith who made the lock,",
					"died suddenly when he had finished",
					"There is not another key like this in the world");
				final int choice5 = multi(script, player, n, false, //do not send over
					"Could I see the key please",
					"That is a good way to keep secrets",
					"I should not disturb someone as tough as you");
				if (choice5 == 0) {
					say(script, player, n, "Could I see the key please, just for a moment");
					keliDialogue(script, player, n, Keli.KEYPLEASE);
				} else if (choice5 == 1) {
					say(script, player, n, "That is a good way to keep secrets");
					keliDialogue(script, player, n, Keli.SECRETS);
				} else if (choice5 == 2) {
					say(script, player, n, "I should not disturb someone as tough as you");
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.KEYPLEASE:
				say(script, player, n,
					"It would be something I can tell my grandchildren",
					"When you are even more famous than you are now");
				npcsay(script, player, n, "As you put it that way, I am sure you can see it",
					"You cannot steal the key, it is on an Adamantite chain",
					"I cannot see the harm");
				player.message("Keli shows you a small key on a stronglooking chain");
				if (player.getQuestStage(this) == 2 && player.getCarriedItems().hasCatalogID(ItemId.SOFT_CLAY.id(), Optional.of(false))) {
					final int menu1 = multi(script, player, n, false, //do not send over
						"Could I touch the key for a moment please",
						"I should not disturb someone as tough as you");
					if (menu1 == 0) {
						say(script, player, n, "Could I touch the key a moment please");
						npcsay(script, player, n, "Only for a moment then");
						// Both lines, the clay, the print and the thanks in one tick,
						// a deliberate deviation (design §2, U216); upstream waits 3 after each line
						// (PrinceAliRescue.java:612, :614).
						mes(script, "You put a piece of your soft clay in your hand");
						mes(script, "As you touch the key, you take an imprint of it");
						// The soft clay may be gone by the end of the touch, a deliberate deviation (design §2, U179).
						if (player.getCarriedItems().remove(new Item(ItemId.SOFT_CLAY.id())) == -1) return;
						give(player, ItemId.KEYPRINT.id(), 1);
						say(script, player, n,
							"Thankyou so much, you are too kind, o great Keli");
						npcsay(script, player, n,
							"You are welcome, run along now, I am very busy");
					} else if (menu1 == 1) {
						say(script, player, n, "I should not disturb someone as tough as you");
						keliDialogue(script, player, n, Keli.NOT_DISTURB);
					}
				} else {
					npcsay(script, player, n, "There, run along now, I am very busy");
				}
				break;
			case Keli.SECRETS:
				npcsay(script, player, n, "It is the best way I know", "Dead men tell no tales");
				say(script, player, n, "I am glad I know none of your secrets, Keli");
				break;
			case Keli.TRAINED:
				npcsay(script, player, n, "I have used a sword since I was a small girl",
					"I stabbed three people before I was 6 years old");
				final int choice6 = multi(script, player, n,
					"What is your latest plan then?",
					"You must have trained a lot for this work",
					"I think Katrine is still tougher");
				if (choice6 == 0) {
					keliDialogue(script, player, n, Keli.PLAN);
				} else if (choice6 == 1) {
					keliDialogue(script, player, n, Keli.TRAINED);
				} else if (choice6 == 2) {
					keliDialogue(script, player, n, Keli.KATRINE);// this is long
				}
				break;
			case Keli.KILLPEOPLE:
				npcsay(script, player,
					n,
					"Theres always someone ready to spread rumours",
					"I heard a rumour the other day, that some men are wearing skirts",
					"If one of my men wore a skirt, he would wish he hadn't");
				final int choice7 = multi(script, player, n,
					"I think Katrine is still tougher",
					"What is your latest plan then?",
					"You must have trained a lot for this work",
					"I should not disturb someone as tough as you");
				if (choice7 == 0) {
					keliDialogue(script, player, n, Keli.KATRINE);
				} else if (choice7 == 1) {
					keliDialogue(script, player, n, Keli.PLAN);
				} else if (choice7 == 2) {
					keliDialogue(script, player, n, Keli.TRAINED);
				} else if (choice7 == 3) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.NEVERHEARD:
				npcsay(script, player, n, "You must be new to this land then",
					"EVERYONE knows of Lady Keli and her prowess with the sword");
				final int choice8 = multi(script, player, n, false, //do not send over
					"No, still doesn't ring a bell",
					"Yes, of course I have heard of you",
					"You must have trained a lot for this work",
					"I should not disturb someone as tough as you");
				if (choice8 == 0) {
					say(script, player, n, "No, your name still doesn't ring a bell");
					keliDialogue(script, player, n, Keli.NOBELL);
				} else if (choice8 == 1) {
					say(script, player, n, "The great Lady Keli, of course I have heard of you");
					keliDialogue(script, player, n, Keli.OFCOURSE);
				} else if (choice8 == 2) {
					say(script, player, n, "You must have trained a lot for this work");
					keliDialogue(script, player, n, Keli.TRAINED);
				} else if (choice8 == 3) {
					say(script, player, n, "I should not disturb someone as tough as you");
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.NOBELL:
				npcsay(script, player, n, "Well, you know of me now",
					"I will ring your bell if you do not show respect");
				final int choice9 = multi(
				script, 	player,
					n,
					"I do not show respect to killers and hoodlums",
					"You must have trained a lot for this work",
					"I should not disturb someone as tough as you, great lady");
				if (choice9 == 0) {
					npcsay(script, player, n, "You should, you really should",
						"I am wealthy enough to place a bounty on your head",
						"Or just remove your head myself",
						"Now go, I am busy, too busy to fight a would-be hoodlum");
				} else if (choice9 == 1) {
					keliDialogue(script, player, n, Keli.TRAINED);
				} else if (choice9 == 2) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
			case Keli.OFCOURSE:
				say(script, player, n, "You are famous in Runescape!");
				npcsay(script, player, n,
					"Thats very kind of you to say. Reputations are not easily earnt",
					"I have managed to succeed where many fail");
				final int menu = multi(script, player, n,
					"I think Katrine is still tougher",
					"What is your latest plan then?",
					"You must have trained a lot for this work",
					"I should not disturb someone as tough as you");
				if (menu == 0) {
					keliDialogue(script, player, n, Keli.KATRINE);
				} else if (menu == 1) {
					keliDialogue(script, player, n, Keli.PLAN);
				} else if (menu == 2) {
					keliDialogue(script, player, n, Keli.TRAINED);
				} else if (menu == 3) {
					keliDialogue(script, player, n, Keli.NOT_DISTURB);
				}
				break;
		}
	}

	private void leelaDialogue(Script script, final Player player, final Npc n, final int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
					say(script, player, n, "What are you waiting here for");
					npcsay(script, player, n, "That is no concern of yours, adventurer");
					break;
				case 2:
					if((player.getCache().hasKey("joe_is_drunk")) && player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
						npcsay(script, player, n, "Great! The guard is now harmless",
								"Now you just need to use the rope on Keli to remove her",
								"Then you can go in and give everything to the prince");
						return;
					}
					// With the whole escape kit Leela goes on from the key to the kit in the key's tick,
					// a deliberate deviation (design §2, U217); upstream ends the talk at the key
					// (PrinceAliRescue.java:756). Without it the talk ends there, as upstream's.
					boolean keyGiven = false;
					if ((player.getCache().hasKey("key_sent")) && !player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
						npcsay(script, player, n,
							"My father sent this key for you, be careful not to lose it");
						// The key with the line, a deliberate deviation (design §2, U216); upstream waits 3
						// (PrinceAliRescue.java:753).
						mes(script, "Leela gives you a copy of the key to the princes door");
						give(player, ItemId.BRONZE_KEY.id(), 1);
						player.getCache().remove("key_sent");
						keyGiven = true;
					}
					if ((!player.getCache().hasKey("joe_is_drunk")) && player.getCarriedItems().hasCatalogID(ItemId.ROPE.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.PINK_SKIRT.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.PASTE.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.BLONDE_WIG.id(), Optional.of(false))) {
						npcsay(script, player, n, "Good, you have all the basic equipment",
							"What are your plans to stop the guard interfering?");
						final int chose = multi(script, player, n,
							"I haven't spoken to him yet",
							"I was going to attack him",
							"I hoped to get him drunk",
							"Maybe I could bribe him to leave");
						if (chose == 0) {
							leelaDialogue(script, player, n, Leela.HAVENT_SPOKE);
						} else if (chose == 1) {
							leelaDialogue(script, player, n, Leela.ATTACK_HIM);
						} else if (chose == 2) {
							leelaDialogue(script, player, n, Leela.DRUNK);
						} else if (chose == 3) {
							leelaDialogue(script, player, n, Leela.BRIBE);
						}
						return;
					}
					if (keyGiven) {
						return;
					}
					say(script, player, n, "I am here to help you free the Prince");
					npcsay(script, player, n, "Your employment is known to me.",
						"Now, do you know all that we need to make the break?");
					String[] choices = new String[] { "I must make a disguise. What do you suggest?",
							"I need to get the key made",
							"What can i do with the guards?",
							"I will go and get the rest of the escape equipment" };
					if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
						choices = new String[] { "I must make a disguise. What do you suggest?",
								"What can i do with the guards?",
								"I will go and get the rest of the escape equipment" };
					}
					int choice = multi(script, player, n, choices);
					if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false)) && choice > 0) {
						//skip option of key made
						choice++;
					}
					if (choice == 0) {
						leelaDialogue(script, player, n, Leela.DISGUISE);
					} else if (choice == 1) {
						leelaDialogue(script, player, n, Leela.KEYMADE);
					} else if (choice == 2) {
						leelaDialogue(script, player, n, Leela.GUARDS);
					} else if (choice == 3) {
						leelaDialogue(script, player, n, Leela.ESCAPE);
					}
					break;
				case 3:
				case -1:
					npcsay(script, player,
						n,
						"Thankyou, Al Kharid will forever owe you for your help",
						"I think that if there is ever anything that needs to be done,",
						"you will be someone they can rely on");
					break;
			}
		}
		switch (cID) {// if you loose your items u need to get them again ? yes.
			// but how, just put the 3 case there too
			case Leela.HAVENT_SPOKE:
				npcsay(script, player, n, "Well, speaking to him may find a weakness he has",
					"See if theres something that could stop him bothering us",
					"Good luck with the guard. When the guard is out you can tie up Keli");
				break;
			case Leela.ATTACK_HIM:
				npcsay(script, player, n, "I don't think you should",
					"If you do the rest of the gang and Keli would attack you",
					"The door guard should be removed first, to make it easy",
					"Good luck with the guard. When the guard is out you can tie up Keli");
				break;

			case Leela.DRUNK:
				npcsay(script, player,
					n,
					"Well, thats possible. These guards do like a drink",
					"I would think it will take at least 3 beers to do it well",
					"You would probably have to do it all at the same time too",
					"The effects of the local beer wear of quickly",
					"Good luck with the guard. When the guard is out you can tie up Keli");
				break;
			case Leela.BRIBE:
				npcsay(script, player,
					n,
					"You could try. I don't think the emir will pay anything towards it",
					"And we did bribe one of their guards once",
					"Keli killed him in front of the other guards, as a deterrent",
					"It would probably take a lot of gold",
					"Good luck with the guard. When the guard is out you can tie up Keli");
				break;
			case Leela.DISGUISE:// Make it, u cant make it with the npc playa talk
				npcsay(script, player, n,
					"Only the lady Keli, can wander about outside the jail",
					"The guards will shoot to kill if they see the prince out",
					"so we need a disguise well enough to fool them at a distance");

				//note: not known if there was a check for regular wig, yet osrs-rs2 didn't feature one
				if (!player.getCarriedItems().hasCatalogID(ItemId.BLONDE_WIG.id(), Optional.of(false))) {
					npcsay(script, player,
						n,
						"You need a wig, maybe made from wool",
						"If you find someone who can work with wool, ask them about it",
						"Then the old witch may be able to help you dye it");
				}
				else {
					npcsay(script, player, n, "The wig you have got, well done");
				}

				npcsay(script, player,
					n,
					!player.getCarriedItems().hasCatalogID(ItemId.PINK_SKIRT.id(), Optional.of(false)) ? "You will need to get a pink skirt, same as Keli's"
						: "You have got the skirt, good");

				if (!player.getCarriedItems().hasCatalogID(ItemId.PASTE.id(), Optional.of(false))) {
					npcsay(script, player,
						n,
						"we still need something to colour the Princes skin lighter",
						"Theres an old witch close to here, she knows about many things",
						"She may know some way to make the skin lighter");
				} else {
					npcsay(script, player, n, "You have the skin paint, well done",
						"I thought you would struggle to make that");
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.BLONDE_WIG.id(), Optional.of(false))
					&& player.getCarriedItems().hasCatalogID(ItemId.PINK_SKIRT.id(), Optional.of(false))
					&& player.getCarriedItems().hasCatalogID(ItemId.PASTE.id(), Optional.of(false))) {
					npcsay(script, player, n, "You do have everything for the disguise");
				}

				if (!player.getCarriedItems().hasCatalogID(ItemId.ROPE.id(), Optional.of(false))) {
					npcsay(script, player,
						n,
						"You will still need some rope to tie up Keli, of course",
						"I heard that there was a good ropemaker around here");
				} else {
					npcsay(script, player, n, "You have rope I see, tie up Keli",
						"that will be the most dangerous part of the plan");

				}

				String[] choices = new String[] { "I need to get the key made",
						"What can i do with the guards?",
						"I will go and get the rest of the escape equipment" };
				if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
					choices = new String[] { "What can i do with the guards?",
							"I will go and get the rest of the escape equipment" };
				}
				int choice = multi(script, player, n, choices);
				if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false)) && choice >= 0) {
					choice++;
				}
				if (choice == 0) {
					leelaDialogue(script, player, n, Leela.KEYMADE);
				} else if (choice == 1) {
					leelaDialogue(script, player, n, Leela.GUARDS);
				} else if (choice == 2) {
					leelaDialogue(script, player, n, Leela.ESCAPE);
				}
				break;

			case Leela.KEYMADE:
				npcsay(script, player,
					n,
					"Yes, that is most important",
					"There is no way you can get the real key.",
					"It is on a chain around Keli's neck. almost impossible to steal",
					"get some soft clay, and get her to show you the key somehow",
					"then take the print, with bronze, to my father");
				break;
			case Leela.GUARDS:
				npcsay(script, player,
					n,
					"Most of the guards will be easy",
					"The disguise will get past them",
					"The only guard who will be a problem will be the one at the door",
					"He is talkative, try to find a weakness in him",
					"We can discuss this more when you have the rest of the escape kit");
				String[] choices2 = new String[] { "I must make a disguise. What do you suggest?",
						"I need to get the key made",
						"I will go and get the rest of the escape equipment" };
				if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
					choices2 = new String[] { "I must make a disguise. What do you suggest?",
							"I will go and get the rest of the escape equipment" };
				}
				int choice2 = multi(script, player, n, choices2);
				if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false)) && choice2 > 0) {
					choice2++;
				}
				if (choice2 == 0) {
					leelaDialogue(script, player, n, Leela.DISGUISE);
				} else if (choice2 == 1) {
					leelaDialogue(script, player, n, Leela.KEYMADE);
				} else if (choice2 == 2) {
					leelaDialogue(script, player, n, Leela.ESCAPE);
				}
				break;
			case Leela.ESCAPE:
				npcsay(script, player, n, "Good, I shall await your return with everything");
				break;
		}
	}

	@Override
	public void onUseNpc(Script script, final Player player, final Npc npc, final Item item) {
		if (npc.getID() == NpcId.LADY_KELI.id() && item.getCatalogId() == ItemId.ROPE.id()) {
			if (player.getCache().hasKey("joe_is_drunk") && player.getQuestStage(this) == 2) {
				npc.remove();
				player.message("You overpower Keli, tie her up, and put her in a cupboard");
			}
			else if (player.getCache().hasKey("joe_is_drunk")) {
				player.message("You have rescued the prince already, you cannot use the same plan again");
			}
			else {
				player.message("You cannot tie Keli up until you have all equipment and disabled the guard");
			}
		}
	}

	@Override
	public void onUseBound(Script script, final Player player, final GameObject obj, final Item item) {
		if (obj.getID() == 45 && item.getCatalogId() == ItemId.BRONZE_KEY.id()) {
			if (obj.getY() == 640) {
				final Npc keli = ifnearvisnpc(script, player, NpcId.LADY_KELI.id(), 20);
				if (player.getX() <= 198) {
					if (keli != null) {
						player.message("You'd better get rid of Lady Keli before trying to go through there");
						return;
					}
					else {
						if (player.getQuestStage(this) == 2) {
							player.message("You unlock the door");
							player.message("You go through the door");
							doDoor(obj, player);
						}
						else {
							player.message("I have no reason to do this");
						}
					}
				}
				else {
					player.message("You go through the door");
					doDoor(obj, player);
				}
			}
		}
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		//border guard in separate file
		if (n.getID() == NpcId.LADY_KELI.id()) {
			keliDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.HASSAN.id()) {
			hassanDialogue(script, player, n);
		} else if (n.getID() == NpcId.OSMAN.id()) {
			osmanDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.JOE.id()) {
			joeDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.LEELA.id()) {
			leelaDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.PRINCE_ALI.id()) {
			princeAliDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.JAILGUARD.id()) {
			jailGuardDialogue(script, player, n);
		}
	}

	@Override
	public void onOpBound(Script script, final Player player, final GameObject obj, final Integer click) {
		if (obj.getID() == 45) {
			if (obj.getY() == 640) {
				final Npc keli = ifnearvisnpc(script, player, NpcId.LADY_KELI.id(), 20);
				if (player.getX() <= 198) {
					if (keli != null) {
						player.message("You'd better get rid of Lady Keli before trying to go through there");
						return;
					}
					player.message("The door is locked");
					if (player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
						player.message("Maybe you should try using your key on it");
					}
				}
				else {
					player.message("You go through the door");
					doDoor(obj, player);
				}
			}
		}
	}

	private void osmanDialogue(Script script, final Player player, final Npc n, final int cID) {
		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
					npcsay(script, player, n, "Hello, I am Osman",
						"What can I assist you with");
					final int choice = multi(script, player, n,
						"You don't seem very tough. Who are you?",
						"I hear wild rumours about a Prince",
						"I am just being nosy.");
					if (choice == 0) {
						npcsay(script, player, n, "I am in the employ of the Emir",
							"That is all you need to know");
					} else if (choice == 1) {
						npcsay(script, player, n, "The prince is not here. He is... away",
							"If you can be trusted, speak to the chancellor, Hassan");
					} else if (choice == 2) {
						npcsay(script, player, n, "That bothers me not",
							"The secrets of Al Kharid protect themselves");
					}
					break;
				case 1:
					say(script, player, n,
						"The chancellor trusts me. I have come for instructions");
					npcsay(script, player, n, "Our Prince is captive by the Lady Keli",
						"We just need to make the rescue",
						"There are three things we need you to do");
					final int menu = multi(script, player, n, false, //do not send over
						"What is first thing I must do?",
						"What is needed second?",
						"And the final thing you need?");
					if (menu == 0) {
						say(script, player, n, "What is the first thing I must do?");
						osmanDialogue(script, player, n, Osman.FIRST);
					} else if (menu == 1) {
						say(script, player, n, "What is needed second?");
						osmanDialogue(script, player, n, Osman.SECOND);
					} else if (menu == 2) {
						say(script, player, n, "And the final thing you need?");
						osmanDialogue(script, player, n, Osman.FINAL);
					}
					break;
				case 2:
					if (player.getCarriedItems().hasCatalogID(ItemId.KEYPRINT.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.BRONZE_BAR.id(), Optional.of(false))) {
						npcsay(script, player, n, "Well done, we can make the key now.");
						player.message("Osman takes the Key imprint and the bronze bar");
						// The key print or the bar may be gone by the end of the line, a deliberate deviation (design §2, U182).
						if (!player.getCarriedItems().hasCatalogID(ItemId.KEYPRINT.id(), Optional.of(false))
							|| !player.getCarriedItems().hasCatalogID(ItemId.BRONZE_BAR.id(), Optional.of(false))) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.KEYPRINT.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.BRONZE_BAR.id()));
						player.getCache().store("key_sent", true);
						player.getCache().store("key_made", true);
						npcsay(script, player, n, "Pick the key up from Leela.",
							"I will let you get 80 coins from the chancellor for getting this key");
						final int wutwut = multi(script, player, n,
							"Thankyou, I will try to find the other items",
							"Can you tell me what I still need to get?");
						if (wutwut == 0) {
						} else if (wutwut == 1) {
							osmanDialogue(script, player, n, Osman.STILL_NEED);
						}
					} else {
						osmanDialogue(script, player, n, Osman.STILL_NEED);
					}
					break;
				case 3:
					npcsay(script, player, n,
						"The prince is safe, and on his way home with Leela");
					npcsay(script, player, n,
						"You can pick up your payment from the chancellor");
					break;
				case -1:
					npcsay(script, player, n, "Well done. A great rescue",
							"I will remember you if I have anything dangerous to do");
					break;
			}
			return;
		}
		switch (cID) {
			case Osman.FIRST:
				npcsay(script, player,
					n,
					"The prince is guarded by some stupid guards, and a clever woman",
					"The woman is our only way to get the prince out",
					"Only she can walk freely about the area",
					"I think you will need to tie her up",
					"one coil of rope should do for that",
					"And then disguise the prince as her to get him out without suspicion");
				say(script, player, n, "How good must the disguise be?");
				npcsay(script, player, n, "Only enough to fool the guards at a distance",
					"Get a skirt like hers. Same colour, same style",
					"We will only have a short time",
					"A blonde wig too. That is up to you to make or find",
					"Something to colour the skin of the prince.",
					"My daughter and top spy, leela, can help you there");
				final int firstMenu = multi(script, player, n,
					"Explain the first thing again", "What is needed second?",
					"And the final thing you need?",
					"Okay, I better go find some things");
				if (firstMenu == 0) {
					osmanDialogue(script, player, n, Osman.FIRST);
				} else if (firstMenu == 1) {
					osmanDialogue(script, player, n, Osman.SECOND);
				} else if (firstMenu == 2) {
					osmanDialogue(script, player, n, Osman.FINAL);
				} else if (firstMenu == 3) {
					osmanDialogue(script, player, n, Osman.BETTER_FIND);
				}
				break;
			case Osman.SECOND:
				npcsay(script, player,
					n,
					"We need the key, or a copy made",
					"If you can get some soft clay, then you can copy the key",
					"If you can convince Lady Keli to show it to you for a moment",
					"She is very boastful. It should not be too hard",
					"Bring the imprint to me, with a bar of bronze.");
				final int choice = multi(script, player, n, false, //do not send over
					"What is first thing I must do?",
					"What exactly is needed second?",
					"And the final thing you need?",
					"Okay, I better go find some things");
				if (choice == 0) {
					say(script, player, n, "What is the first thing I must do?");
					osmanDialogue(script, player, n, Osman.FIRST);
				} else if (choice == 1) {
					say(script, player, n, "What exactly is needed second?");
					osmanDialogue(script, player, n, Osman.SECOND);
				} else if (choice == 2) {
					say(script, player, n, "And the final thing you need?");
					osmanDialogue(script, player, n, Osman.FINAL);
				} else if (choice == 3) {
					say(script, player, n, "Okay, I better go find some things");
					osmanDialogue(script, player, n, Osman.BETTER_FIND);
				}
				break;
			case Osman.FINAL:
				npcsay(script, player, n, "You will need to stop the guard at the door",
					"Find out if he has any weaknesses, and use them");
				final int finalChoice = multi(script, player, n, false, //do not send over
					"What is first thing I must do?", "What is needed second?",
					"Okay, I better go find some things");
				if (finalChoice == 0) {
					say(script, player, n, "What is the first thing I must do?");
					osmanDialogue(script, player, n, Osman.FIRST);
				} else if (finalChoice == 1) {
					say(script, player, n, "What is needed second?");
					osmanDialogue(script, player, n, Osman.SECOND);
				} else if (finalChoice == 2) {
					say(script, player, n, "Okay, I better go find some things");
					osmanDialogue(script, player, n, Osman.BETTER_FIND);
				}
				break;
			case Osman.BETTER_FIND:
				npcsay(script, player, n, "May good luck travel with you",
					"Don't forget to find Leela. It can't be done without her help");
				player.updateQuestStage(this, 2);
				break;
			case Osman.STILL_NEED:
				npcsay(script, player, n, "Let me check. You need:");
				if (!player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
					npcsay(script, player, n,
						"A print of the key in soft clay, and a bronze bar");
					npcsay(script, player, n, "Then collect the key from Leela");
				} else {
					npcsay(script, player, n, "You have the key, good");
				}
				npcsay(script, player,
					n,
					!player.getCarriedItems().hasCatalogID(ItemId.BLONDE_WIG.id(), Optional.of(false)) ? "You need to make a Blonde Wig somehow. Leela may help"
						: "The wig you have got, well done");
				npcsay(script, player, n, !player.getCarriedItems().hasCatalogID(ItemId.PINK_SKIRT.id(), Optional.of(false)) ? "A skirt the same as Keli's,"
					: "You have the skirt, good");
				npcsay(script, player,
					n,
					!player.getCarriedItems().hasCatalogID(ItemId.PASTE.id(), Optional.of(false)) ? "Something to colour the Princes skin lighter"
						: "You have the skin paint, well done",
					"I thought you would struggle to make that");
				npcsay(script, player, n, !player.getCarriedItems().hasCatalogID(ItemId.ROPE.id(), Optional.of(false)) ? "Rope to tie Keli up with"
					: "Yes, you have the rope.");
				npcsay(script, player, n,
					"You still need some way to stop the guard from interfering");

				npcsay(script, player, n, "Once you have everything, Go to Leela",
					"she must be ready to get the prince away");
				break;

		}
	}

	private void princeAliDialogue(Script script, final Player player, final Npc n, final int cID) {
		switch (player.getQuestStage(this)) {
			case 2:
				say(script, player, n, "Prince, I come to rescue you");
				npcsay(script, player, n, "That is very very kind of you, how do I get out?");
				say(script, player, n, "With a disguise, I have removed the Lady Keli",
					"She is tied up, but will not stay tied up for long");
				if (!player.getCarriedItems().hasCatalogID(ItemId.BLONDE_WIG.id(), Optional.of(false))
					|| !player.getCarriedItems().hasCatalogID(ItemId.PINK_SKIRT.id(), Optional.of(false))
					|| !player.getCarriedItems().hasCatalogID(ItemId.PASTE.id(), Optional.of(false))
					|| !player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) {
					//from behavior on osrs just returns, no evidence rsc had otherwise behavior
					return;
				}
				say(script, player, n, "Take this disguise, and this key");
				// The disguise or the key may be gone by the end of the line, a deliberate deviation (design §2, U182).
				if (!player.getCarriedItems().hasCatalogID(ItemId.BLONDE_WIG.id(), Optional.of(false))
					|| !player.getCarriedItems().hasCatalogID(ItemId.PINK_SKIRT.id(), Optional.of(false))
					|| !player.getCarriedItems().hasCatalogID(ItemId.PASTE.id(), Optional.of(false))
					|| !player.getCarriedItems().hasCatalogID(ItemId.BRONZE_KEY.id(), Optional.of(false))) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.BLONDE_WIG.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.PINK_SKIRT.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.PASTE.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.BRONZE_KEY.id()));
				// The prince's line with the hand-over, and the escape's three lines in one tick,
				// a deliberate deviation (design §2, U216); upstream waits 3 after the hand-over and 2 between those
				// lines (PrinceAliRescue.java:1258, :1265, :1268).
				mes(script, "You hand the disguise and the key to the prince");
				final Npc ladyAli = changenpc(n, NpcId.PRINCE_ALI_DISGUISE.id(), false);
				npcsay(script, player, ladyAli, "Thankyou my friend, I must leave you now",
					"My father will pay you well for this");
				say(script, player, ladyAli, "Go to Leela, she is close to here");
				ladyAli.remove();
				mes(script, "The prince has escaped, well done!");
				mes(script, "You are now a friend of Al kharid");
				if (player.getConfig().BASED_MAP_DATA >= 18 && player.getClientVersion() >= 56) {
					mes(script, "And may pass through the Al Kharid toll gate for free");
				}
				delay(script, 2);
				player.updateQuestStage(this, 3);
				break;
			case 3:
			case -1:
				npcsay(script, player, n, "I owe you my life for that escape",
						"You cannot help me this time, they know who you are",
						"Go in peace, friend of Al Kharid");
				break;
		}
	}

	class Joe {

		static final int BEER = 6;
		static final int BETTERLEAVE = 3;
		static final int BOY = 2;
		static final int BUYWITH = 4;
		static final int CHILL = 0;
		static final int LIFE = 1;
		static final int MOREMONEY = 5;

	}

	class Keli {
		static final int BESURE = 9;
		static final int FAMOUS = 0;
		static final int GREAT = 10;
		static final int KATRINE = 1;
		static final int KEYPLEASE = 14;
		static final int KILLPEOPLE = 5;
		static final int NEVERHEARD = 7;
		static final int NOBELL = 12;
		static final int NOT_DISTURB = 2;
		static final int OFCOURSE = 13;
		static final int PLAN = 3;
		static final int SECRETS = 11;
		static final int SKILLFUL = 8;
		static final int TRAINED = 4;
	}

	class Leela {

		static final int ATTACK_HIM = 6;
		static final int BRIBE = 5;
		static final int DISGUISE = 0;
		static final int DRUNK = 4;
		static final int ESCAPE = 3;
		static final int GUARDS = 2;
		static final int HAVENT_SPOKE = 7;
		static final int KEYMADE = 1;

	}

	// NOTE: Lady dissapear when you tie her up, when you rescue prince he gets
	// switched to lady. after talking she dissapear again. Then she respawns
	// with joe the guard

	class Osman {
		static final int BETTER_FIND = 3;
		static final int FINAL = 2;
		static final int FIRST = 0;
		static final int SECOND = 1;
		static final int STILL_NEED = 4;
	}

}
