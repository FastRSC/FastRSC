package fastrsc.content.plugins.authentic.quests.members;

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
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;
import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class FightArena implements QuestInterface, TalkNpcTrigger,
	OpLocTrigger,
	UseLocTrigger,
	KillNpcTrigger {

	private static final int GUARDS_CUPBOARD_OPEN = 382;
	private static final int GUARDS_CUPBOARD_CLOSED = 381;

	@Override
	public int getQuestId() {
		return Quests.FIGHT_ARENA;
	}

	@Override
	public String getQuestName() {
		return "Fight Arena (members)";
	}

	@Override
	public int getQuestPoints() {
		return Quest.FIGHT_ARENA.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		mes(script, "you have completed the fight arena quest");
		delay(script, 3);
		mes(script, "Lady Servil gives you 1000 gold coins");
		delay(script, 3);
		mes(script, "you gain two quest points");
		delay(script, 3);
		give(player, ItemId.COINS.id(), 1000);
		final QuestReward reward = Quest.FIGHT_ARENA.reward();
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		player.getCache().remove("freed_servil");
		player.getCache().remove("killed_ogre");
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return DataConversions.inArray(new int[] {NpcId.LADY_SERVIL.id(), NpcId.LOCAL.id(), NpcId.GUARD_KHAZARD_BRIBABLE.id(), NpcId.GUARD_KHAZARD_BYPRISONER.id(),
				NpcId.GUARD_KHAZARD_MACE.id(), NpcId.JEREMY_SERVIL.id(), NpcId.HENGRAD.id(), NpcId.GENERAL_KHAZARD.id()}, n.getID());
	}

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return DataConversions.inArray(new int[] {NpcId.KHAZARD_SCORPION.id(), NpcId.KHAZARD_OGRE.id(),
				NpcId.BOUNCER.id(), NpcId.GENERAL_KHAZARD.id()}, n.getID());
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (n.getID() ==  NpcId.KHAZARD_OGRE.id()) {
			if (!player.getCache().hasKey("killed_ogre")) {
				player.getCache().store("killed_ogre", true);
			}
			player.message("You kill the ogre");
			mes(script, "Jeremy's father survives");
			delay(script, 3);
			Npc justin = ifnearvisnpc(script, player, NpcId.JUSTIN_SERVIL.id(), 15);
			if (justin != null) {
				npcsay(script, player, justin, "You saved my life and my son's",
					"I am eternally in your debt brave traveller");
			}
			addnpc(player.getWorld(), NpcId.GENERAL_KHAZARD.id(), 613, 708, 30000);
			delay(script, 2);
			Npc general = ifnearvisnpc(script, player, NpcId.GENERAL_KHAZARD.id(), 8);
			if (general != null) {
				npcsay(script, player,
					general,
					"Haha, well done, well done that was rather entertaining",
					"I'm the great General Khazard",
					"And the two men you just saved are my property");
				say(script, player, general, "They belong to no one");
				npcsay(script, player, general, "I suppose we could find some arrangement",
					"for their freedom... hmmmm");
				say(script, player, general, "What do you mean?");
				npcsay(script, player,
					general,
					"I'll let them go but you must stay and fight for me",
					"You'll make me double the gold if you manage to last a few fights",
					"Guards! take him away!");
				player.message("Khazard's men have locked you in a cell");
				player.teleport(609, 715, false);
				general.remove();
			}
		}
		else if (n.getID() == NpcId.KHAZARD_SCORPION.id()) {
			player.message("You defeat the scorpion");
			addnpc(player.getWorld(), NpcId.GENERAL_KHAZARD.id(), 613, 708, 30000);
			delay(script, 2);
			Npc generalAgain = ifnearvisnpc(script, player, NpcId.GENERAL_KHAZARD.id(), 15);
			if (generalAgain != null) {
				npcsay(script, player, generalAgain, "Not bad, not bad at all",
					"I think you need a tougher challenge",
					"Time for my puppy", "Guards, guards bring on bouncer");
				generalAgain.remove();
			}
			mes(script, "From above you hear a voice...");
			delay(script, 3);
			mes(script, "Ladies and gentlemen!");
			delay(script, 3);
			mes(script, "Todays second round");
			delay(script, 3);
			addnpc(player.getWorld(), NpcId.BOUNCER.id(), 612, 708, (int)TimeUnit.SECONDS.toMillis(1000));
			player.message("between the Outsider and bouncer");
			Npc bouncer = player.getWorld().getNpcById(NpcId.BOUNCER.id());
			if (bouncer != null) {
				bouncer.setChasing(player);
			}
		}
		else if (n.getID() == NpcId.BOUNCER.id()) {
			if (player.getQuestStage(getQuestId()) != 2) {
				return;
			}
			player.message("You defeat bouncer");
			addnpc(player.getWorld(), NpcId.GENERAL_KHAZARD.id(), 613, 708, (int)TimeUnit.SECONDS.toMillis(1000));
			delay(script, 2);
			Npc generalAgain = ifnearvisnpc(script, player, NpcId.GENERAL_KHAZARD.id(), 15);
			if (generalAgain != null) {
				npcsay(script, player, generalAgain, "nooooo! bouncer, how dare you?",
					"you've taken the life of my only friend!");
				player.message("Khazard looks very angry");
				npcsay(script, player, generalAgain,
					"now you'll suffer traveller, prepare to meet your maker");
				mes(script, "No, he doesn't look happy at all");
				delay(script, 3);
				mes(script, "You might want to run for it");
				delay(script, 3);
				mes(script, "Go back to lady servil to claim your reward");
				delay(script, 3);
				generalAgain.setChasing(player);
			}
			player.updateQuestStage(getQuestId(), 3);
		}
		else if (n.getID() == NpcId.GENERAL_KHAZARD.id()) {
			player.message("You kill general khazard");
			player.message("but he shall return");
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.HENGRAD.id()) {
			if (player.getQuestStage(getQuestId()) == 2
				&& player.getCache().hasKey("killed_ogre")) {
				say(script, player, n, "Are you ok stranger?");
				npcsay(script, player, n, "I'm fine thanks, my name's Hengrad",
					"So khazard got his hands on you too?");
				say(script, player, n, "I'm afraid so");
				npcsay(script, player, n, "If you're lucky you may last as long as me");
				say(script, player, n, "How long have you been here?");
				npcsay(script, player,
					n,
					"I've been in khazard's prisons ever since i can remember",
					"I was a child when his men kidnapped me",
					"My whole life has been spent killing and fighting",
					"All in the hope that one day I'll escape");
				say(script, player, n, "Don't give up");
				npcsay(script, player, n, "Thanks friend..wait..sshh,the guard is coming",
					"He'll be taking one of us to the arena");
				mes(script, "A guard approaches the cell");
				delay(script, 3);
				npcsay(script, player, n, "Looks like it's you,good luck friend");
				mes(script, "The guard leads you to the arena");
				delay(script, 3);
				mes(script, "For your battle");
				delay(script, 3);
				player.teleport(609, 705, false);
				mes(script, "From above you hear a voice...");
				delay(script, 3);
				mes(script, "Ladies and gentlemen!");
				delay(script, 3);
				mes(script, "Todays first fight between the outsider");
				delay(script, 3);
				mes(script, "And everyone's favorite scorpion has begun");
				delay(script, 3);
				addnpc(player.getWorld(), NpcId.KHAZARD_SCORPION.id(), 609, 707, (int)TimeUnit.SECONDS.toMillis(1000));
				Npc scorp = player.getWorld().getNpcById(NpcId.KHAZARD_SCORPION.id());
				if (scorp != null) {
					scorp.setChasing(player);
				}
			}
		}
		else if (n.getID() == NpcId.JEREMY_SERVIL.id()) {
			if ((player.getQuestStage(getQuestId()) >= 3)
				|| player.getQuestStage(getQuestId()) == -1) {
				player.message("You need to kill the creatures in the arena");
				return;
			}
			if (player.getQuestStage(getQuestId()) == 2
				&& player.getCache().hasKey("freed_servil")) {
				say(script, player, n, "Jeremy where's your father?");
				npcsay(script, player, n, "Quick, help him! that beast will kill him",
					"He can't fight! he's too old!");
				mes(script, "You see Jeremy's father Justin");
				delay(script, 3);
				mes(script, "Trying to escape an ogre");
				delay(script, 3);
				npcsay(script, player, n, "Please help him!");
				addnpc(player.getWorld(), NpcId.KHAZARD_OGRE.id(), 611, 706, (int)TimeUnit.SECONDS.toMillis(1000));
				Npc ogre = player.getWorld().getNpcById(NpcId.KHAZARD_OGRE.id());
				if (ogre != null) {
					ogre.setChasing(player);
				}
			}
		}
		else if (n.getID() == NpcId.GUARD_KHAZARD.id()) {
			if (player.getQuestStage(getQuestId()) == 3
				|| player.getQuestStage(getQuestId()) == -1) {
				say(script, player, n, "hello");
				npcsay(script, player, n, "You're the outsider who killed bouncer!",
					"on-guard fiend!");
				n.setChasing(player);
				return;
			}
			if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
				&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
				say(script, player, n, "hello");
				npcsay(script, player, n, "damn thieves, that was good armour",
					"did you see anyone around here?");
				say(script, player, n, "me? no, no one");
				npcsay(script, player, n, "hmmmmm");
			} else {
				say(script, player, n, "Hello");
				npcsay(script, player, n, "Who goes there?");
				say(script, player, n, "..er .. i'm..");
				npcsay(script, player, n, "I don't know you",
					"Get out of my house strange");
				player.message("He doesn't seem too friendly");
			}
		}
		else if (n.getID() == NpcId.GUARD_KHAZARD_MACE.id()) {
			if (player.getQuestStage(getQuestId()) == 3
				|| player.getQuestStage(getQuestId()) == -1) {
				say(script, player, n, "hello");
				npcsay(script, player, n, "you're the outsider who killed bouncer",
					"die traitor!");
				n.setChasing(player);
				return;
			}
			say(script, player, n, "hello");
			if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
				&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
				npcsay(script, player, n, "can i help you stranger?",
					"oh.. you're a guard as well", "that's ok then",
					"we don't like outsiders around here");
			} else {
				npcsay(script, player, n, "i don't know you stranger", "get of our land");
				n.setChasing(player);
			}
		}
		else if (n.getID() == NpcId.GUARD_KHAZARD_BYPRISONER.id()) {
			if (player.getQuestStage(getQuestId()) >= 2 || player.getQuestStage(getQuestId()) == -1) {
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
					&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
					if (DataConversions.getRandom(script).nextBoolean()) {
						say(script, player, n, "hello again");
						npcsay(script, player, n, "i hope you're keeping busy?");
						say(script, player, n, "of course");
					} else {
						say(script, player, n, "hello");
						npcsay(script, player, n, "hello, hope you're keeping busy?");
						say(script, player, n, "of course");
					}
					if (player.getQuestStage(getQuestId()) != 2) {
						npcsay(script, player, n, "General Khazard doesn't tolerate the lazy",
							"if you're not keeping busy",
							"i'll practice my combat skills on your hide");
					}
				} else {
					npcsay(script, player, n, "this area is restricted, leave now",
						"OUT and don't come back!");
					mes(script, "the guard has thrown you out");
					delay(script, 3);
					player.teleport(602, 717, false);
				}
				return;
			}
			say(script, player, n, "long live General Khazard");
			npcsay(script, player, n, "erm.. yes.. soldier", "i take it you're new");
			say(script, player, n, "you could say that");
			npcsay(script, player, n, "Khazard died two hundred years ago",
				"however his dark spirit remains",
				"in the form of the undead maniac...General Khazard",
				"remember he is your master, always watching",
				"you got that, newbie?");
			say(script, player, n, "undead, maniac, master, got it - loud and clear");
		}
		else if (n.getID() == NpcId.GUARD_KHAZARD_BRIBABLE.id()) {
			if (player.getQuestStage(getQuestId()) == 3
				|| player.getQuestStage(getQuestId()) == -1) {
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
					&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
					say(script, player, n, "hello");
					npcsay(script, player, n, "less chat and more work",
						"i can't stand lazy guards");
				} else {
					npcsay(script, player, n, "this area is restricted, leave now",
						"OUT and don't come back!");
					mes(script, "the guard has thrown you out");
					delay(script, 3);
					player.teleport(621, 698, false);
				}
				return;
			}
			if (player.getCache().hasKey("guard_sleeping")
				|| player.getCache().hasKey("freed_servil")) {
				if (player.getCarriedItems().hasCatalogID(ItemId.KHAZARD_CELL_KEYS.id(), Optional.of(false))) {
					npcsay(script, player, n, "please, let me rest");
				} else {
					say(script, player, n, "i've lost the keys");
					npcsay(script, player, n, "what?! you're foolish..",
						"hiccup.. and i'm drunk",
						"here, i've got another set");
					give(player, ItemId.KHAZARD_CELL_KEYS.id(), 1);
				}
				return;
			}
			if (player.getQuestStage(getQuestId()) == 2) {
				say(script, player, n, "hello again");
				npcsay(script, player,
					n,
					"bored, bored, bored",
					"you would think the slaves would be more entertaining",
					"selfish.. the lot of 'em");
				if (player.getCarriedItems().hasCatalogID(ItemId.KHALI_BREW.id(), Optional.of(false))) {
					say(script, player, n, "do you still fancy a drink?");
					npcsay(script, player, n,
						"I really shouldn't... ok then, just the one",
						"this stuff looks good");
					// The brew may be gone by the end of the talk, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.KHALI_BREW.id())) == -1) return;
					mes(script, "the guard takes a mouthful of drink");
					delay(script, 3);
					npcsay(script, player, n, "blimey this stuff is pretty good",
						"it's not too strong is it?");
					say(script, player, n, "no, not at all, you'll be fine");
					mes(script, "the guard finishes the bottle");
					delay(script, 3);
					npcsay(script, player, n, "that is some gooood stuff",
						"yeah... woooh... yeah");
					mes(script, "the guard seems quite typsy");
					delay(script, 3);
					say(script, player, n, "are you alright?");
					npcsay(script, player, n, "yeesshh, ooohh, 'hiccup'",
						"maybe i should relax for a while....");
					say(script, player, n, "good idea, i'll look after the prisoners");
					npcsay(script, player, n, "ok then, here, 'hiccup',",
						"take these keys",
						"any trouble you give 'em a good beating");
					say(script, player, n, "no problem, i'll keep them in line");
					npcsay(script, player, n, "zzzzz zzzzz zzzzz");
					mes(script, "the guard is asleep");
					delay(script, 3);
					player.getCache().store("guard_sleeping", true);
					give(player, ItemId.KHAZARD_CELL_KEYS.id(), 1);
				}
				return;
			}
			say(script, player, n, "long live General Khazard");
			npcsay(script, player, n, "erm.. yes.. quite right",
				"have you come to laugh at the fight slaves?",
				"i used to really enjoy it",
				"but after a while they become quite boring",
				"now i just want a decent drink",
				"mind you, too much khali brew and i'll fall asleep");
		}
		else if (n.getID() == NpcId.LOCAL.id()) {
			if (player.getQuestStage(getQuestId()) == 3
				|| player.getQuestStage(getQuestId()) == -1) {
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
					&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
					say(script, player, n, "hello");
					npcsay(script, player, n, "please, i haven't done anything");
					say(script, player, n, "what?");
					npcsay(script, player, n, "i love General Khazard, please believe me");
				} else {
					say(script, player, n, "hello");
					npcsay(script, player, n, "hello stranger",
						"Khazard's got some great fights lined up this week",
						"i can't wait");
				}
				return;
			}
			if (player.getQuestStage(getQuestId()) == 2) {
				say(script, player, n, "hello");
				npcsay(script, player, n, "are you enjoying the arena?",
					"i heard the servil family are fighting soon",
					"should be very entertaining");
				return;
			}
			if (player.getQuestStage(getQuestId()) == 1) {
				say(script, player, n, "hello");
				npcsay(script, player, n, "hello stranger are you new to these parts?");
				say(script, player, n, "i suppose i am");
				npcsay(script, player, n, "what's your business?");
				say(script, player, n, "just visiting friends in the cells");
				npcsay(script, player, n, "visiting, that's funny",
					"only khazard guards are allowed to see prisoners",
					"so unless you know where to get some khazard armour",
					"you won't be visiting anyone");
				return;
			}
			say(script, player, n, "hello");
			npcsay(script, player, n, "hello stranger are you new to these parts?",
				"you look lost",
				"i suppose you're here for the fight arena?",
				"there are some rich folk fighting tomorrow",
				"should be entertaining");
		}
		else if (n.getID() == NpcId.LADY_SERVIL.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
					say(script, player, n, "hi there, looks like you're in some trouble");
					npcsay(script, player, n, "oh, i wish this broken cart was my only problem");
					npcsay(script, player, n, "sob.. i've got to find my family.. sob");
					int first = multi(script, player, n, "I hope you can, good luck",
						"can i help you?");
					if (first == 0) {
						npcsay(script, player, n, " sob..sob");
					} else if (first == 1) {
						npcsay(script, player, n, "sob.. would you? please?",
							"i'm Lady Servil, my husband's Sir Servil",
							"we were travelling north with my son",
							"when we were ambushed by general Khazard's men");
						say(script, player, n, "general Khazard? i haven't heard of him");
						npcsay(script, player, n, "he's been after me ever since i",
							"declined his hand in marriage",
							"now he's kidnapped my husband and son",
							"to fight slaves in his",
							"battle arena, to the south of here",
							"i hate to think what he'll do to them",
							"he's a sick, twisted man");
						say(script, player, n, "I'll try my best to return your family");
						npcsay(script, player, n, "please do, i'm a wealthy woman",
							"and can reward you handsomely",
							"i'll be waiting for you here");
						player.updateQuestStage(getQuestId(), 1);
					}
					break;
				case 1:
				case 2:
					if (!player.getCache().hasKey("freed_servil")) {
						say(script, player, n, "hello Lady Servil");
						npcsay(script, player, n, "Brave traveller, please..bring back my family");
					} else {
						say(script, player, n, "Lady Servil, i've freed your son",
							"but he has returned to the arena to try and help your husband");
						npcsay(script, player, n, "oh no, they won't stand a chance",
							"please go back and help");
					}
					break;
				case 3:
					say(script, player, n, "Lady Servil");
					npcsay(script, player, n, "you're alive, i thought Khazard's men took you",
						"My son and husband are safe and recovering at home",
						"without you they would certainly be dead",
						"I am truly grateful for your service",
						"all i can offer in return is material wealth",
						"please take these coins and enjoy");
					player.sendQuestComplete(script, Quests.FIGHT_ARENA);
					break;
				case -1:
					say(script, player, n, "Hello lady Servil");
					npcsay(script, player, n, "oh hello my dear",
						"my husband and son are resting",
						"while i wait for the cart fixer");
					say(script, player, n, "hope he's not too long");
					npcsay(script, player, n, "thanks again for everything");
					break;
			}
		} else if (n.getID() == NpcId.GENERAL_KHAZARD.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
				case 2:
					// unsure if at stage 2 would have had different
					say(script, player, n, "hello");
					npcsay(script, player, n, "who dares enter my home?",
						"you, a feeble traveller");
					say(script, player, n, "..feeble!");
					npcsay(script, player, n, "i'll enjoy spilling your blood",
						"face your doom!");
					n.startCombat(player);
					break;
				case 3:
				case -1:
					say(script, player, n, "i thought i was rid of you");
					npcsay(script, player, n, "you might not believe it young one",
						"but you can't kill what's already dead",
						"die, foul smelling creature");
					n.startCombat(player);
					break;
			}
		}

	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return (obj.getID() == GUARDS_CUPBOARD_OPEN || obj.getID() == GUARDS_CUPBOARD_CLOSED) && (obj.getY() == 683 || obj.getY() == 1623)
				|| (obj.getID() == 371 && (obj.getY() == 700 || obj.getY() == 707)) || (obj.getID() == 371 && obj.getY() == 716);
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if ((obj.getID() == GUARDS_CUPBOARD_OPEN || obj.getID() == GUARDS_CUPBOARD_CLOSED) && (obj.getY() == 683 || obj.getY() == 1623)) {
			if (command.equalsIgnoreCase("open")) {
				openCupboard(obj, player, GUARDS_CUPBOARD_OPEN);
			} else if (command.equalsIgnoreCase("close")) {
				closeCupboard(obj, player, GUARDS_CUPBOARD_CLOSED);
			} else {
				if (!player.getCarriedItems().hasCatalogID(ItemId.KHAZARD_CHAINMAIL.id(), Optional.empty())
					&& !player.getCarriedItems().hasCatalogID(ItemId.KHAZARD_HELMET.id(), Optional.empty())
					&& player.getQuestStage(getQuestId()) >= 1) {
					player.message("You search the cupboard...");
					player.message("You find a khazard helmet");
					player.message("You find a khazard chainmail");
					give(player, ItemId.KHAZARD_CHAINMAIL.id(), 1);
					give(player, ItemId.KHAZARD_HELMET.id(), 1);
				} else {
					player.message("You search the cupboard, but find nothing");
				}
			}
		}
		else if (obj.getID() == 371 && (obj.getY() == 700 || obj.getY() == 707)) {
			Npc joe = ifnearvisnpc(script, player, NpcId.FIGHTSLAVE_JOE.id(), 5);
			if (joe != null) {
				say(script, player, joe, "are you ok?");
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
					&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
					npcsay(script, player, joe, "spare me your fake pity",
						"I spit on Khazard's grave and all who do his bidding");
				} else {
					npcsay(script, player, joe, "you're not safe here traveller",
						"leave while you still can");
				}
			}

			Npc kelvin = ifnearvisnpc(script, player, NpcId.FIGHTSLAVE_KELVIN.id(), 5);
			if (kelvin != null) {
				say(script, player, kelvin, "hello there");
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_HELMET.id())
					&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.KHAZARD_CHAINMAIL.id())) {
					npcsay(script, player, kelvin, "get away, get away",
						"one day i'll have my revenge",
						"and i'll have all your heads!");
				} else {
					npcsay(script, player, kelvin, "you're a brave man",
						"if the guards get you",
						"you'll be in here next");
				}
			}
		}
		else if (obj.getID() == 371 && obj.getY() == 716) {
			if (player.getCache().hasKey("freed_servil")
				|| player.getQuestStage(getQuestId()) == 3
				|| player.getQuestStage(getQuestId()) == -1) {
				player.message("You have already freed jeremy");
				return;
			}
			Npc servil = ifnearvisnpc(script, player, NpcId.JEREMY_SERVIL.id(), 5);
			if (servil != null) {
				if (player.getCache().hasKey("guard_sleeping") && player.getCarriedItems().hasCatalogID(ItemId.KHAZARD_CELL_KEYS.id(), Optional.of(false))) {
					say(script, player, servil, "Jeremy, look, I have the cell keys");
					npcsay(script, player, servil, "Wow! Please help me");
					say(script, player, servil, "ok, keep quiet");
					npcsay(script, player, servil, "Set me free then we can find dad");
					mes(script, "You use your key to open the cell door");
					delay(script, 3);
					mes(script, "The gate swings open");
					delay(script, 3);
					player.playSound("opendoor");
					player.getWorld().replaceGameObject(obj,
						new GameObject(obj.getWorld(), obj.getLocation(), 181, obj
							.getDirection(), obj.getType()));
					player.getWorld().delayedSpawnObject(obj.getLoc(), (int) config(script).scaledGameMs(3000));
					servil.teleport(605, 718);
					say(script, player, servil,
						"There you go, now we need to find your father");
					npcsay(script, player, servil, "I overheard a guard talking",
						"I think they've taken him to the arena");
					say(script, player, servil, "OK we'd better hurry");
					npcsay(script, player, servil, " I'll run ahead");
					servil.remove();
					player.getCache().store("freed_servil", true);
					player.getCache().remove("guard_sleeping");
					Npc guard = ifnearvisnpc(script, player, NpcId.GUARD_KHAZARD_BYPRISONER.id(), 5);
					if (guard != null) {
						npcsay(script, player, guard, "What are you doing?",
							"It's an imposter!");
						delay(script, 2);
						guard.setChasing(player);
					}
					return;
				}
				npcsay(script, player, servil, "I'm Jeremy Servil",
					"Please sir, don't hurt me");
				say(script, player, servil, "I'm here to help",
					"Where do they keep the keys?");
				npcsay(script, player, servil, "The guard keeps them.. always");
				player.updateQuestStage(getQuestId(), 2);
			}
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == 371 && obj.getY() == 716 && item.getCatalogId() == ItemId.KHAZARD_CELL_KEYS.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == 371 && obj.getY() == 716 && item.getCatalogId() == ItemId.KHAZARD_CELL_KEYS.id()) {
			player.message("To unlock the gate, left click on it");
		}
	}

}
