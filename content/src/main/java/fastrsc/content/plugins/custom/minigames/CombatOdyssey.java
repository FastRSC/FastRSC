package fastrsc.content.plugins.custom.minigames;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.content.minigame.combatodyssey.Task;
import fastrsc.content.api.content.minigame.combatodyssey.Tier;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;
import org.apache.commons.lang3.tuple.Pair;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class CombatOdyssey implements DropObjTrigger, KillNpcTrigger, OpInvTrigger, TalkNpcTrigger,
	UseInvTrigger, UseNpcTrigger, UsePlayerTrigger {
	// INTRODUCTION STAGES
	public static final int NOT_STARTED = 0;
	public static final int TALKED_TO_RADIMUS = 1;
	public static final int MET_BIGGUM = 2;
	public static final int IN_PROGRESS = -1;

	// Task info enums
	private static final int CURRENT_TIER = 0;
	private static final int CURRENT_TASK = 1;
	private static final int CURRENT_KILLS = 2;

	private static final int[] biggumFavoriteFood = new int[]{
		ItemId.RAW_CHICKEN.id(),
		ItemId.RAW_OOMLIE_MEAT.id(),
		ItemId.RAW_OOMLIE_MEAT_PARCEL.id(),
		ItemId.COOKED_OOMLIE_MEAT_PARCEL.id()
	};

	public static boolean biggumMissing(Script script) {
		if (!ifheld(script, ItemId.BIGGUM_FLODROT.id(), 1)) {
			mes(script, "You need Biggum Flodrot to continue the Odyssey!");
			delay(script, 3);
			mes(script, "You can probably find him at the Legend's Guild");
			return true;
		}
		return false;
	}

	public static void recoverBiggum(Script script, Player player) {
		mes(script, "A small goblin scampers across the floor and jumps into your backpack");
		give(script, ItemId.BIGGUM_FLODROT.id(), 1);
		delay(script, 3);
	}

	public static void meetBiggum(Script script, Player player) {
		Functions.thinkbubble(script, new Item(ItemId.BIGGUM_FLODROT.id()));
		mes(script, "A small goblin scampers across the floor and jumps into your backpack");
		give(script, ItemId.BIGGUM_FLODROT.id(), 1);
		delay(script, 3);
		biggumSay(script, player, "Oi! Psst! You there, big human person!");
		say(script, "Huh? Get out of my backpack you awful creature!");
		biggumSay(script, player, "Am absolutely not awful! Am here to make proposition");
		say(script, "What sort of proposition could a backpack goblin possibly make?");
		biggumSay(script, player, "You goin' on a big long killing spree, yes?",
			"Me looking for big long adventure, me join big dumb human");
		say(script, "And why should I let you join me?");
		biggumSay(script, player, "Big long killing spree has many tasks",
			"Many things to keep track of, yes?",
			"Biggum keep track of dirty, boring paperwork for you",
			"And big dumb human brings Biggum on big long killing spree");
		say(script, "I suppose that could work...",
			"what's in it for you?");
		biggumSay(script, player, "Me greatest adventurer of ironclaw tribe",
			"Only greatest adventures good enough for Biggum Flodrot");
		say(script, "Very well then, where should we start?");
		biggumSay(script, player, "Now go talk with goblin generals in village of north Fallington",
			"They tell big dumb human what first things to kill");
		setIntroStage(player, MET_BIGGUM);
	}

	public static void radimusDialog(Script script, Player player, Npc npc) {
		int introStage = getIntroStage(player);
		switch (introStage) {
			case NOT_STARTED:
				npcsay(script, "Hello there! How are you enjoying the Legends Guild?");
				if (getPrestige(player) < 1) {
					say(script, "It's great!");
					npcsay(script, "I have a task for you that is truly fit for a legend",
						"You will fight beasts in the highest mountains and the darkest caves",
						"From everyday foes to obscure, forgotten monsters",
						"A combat odyssey if you will",
						"If you do this, I will reward you an item truly fit for a legend",
						"Something no one has worn for hundreds of years, not even me",
						"What say you?");
					if (multi(script, "That sounds like just the task for me!",
						"That sounds like more than I am currently able to handle") != 0) return;
					npcsay(script, "Excellent!",
						"You may go and talk to Siegfried upstairs",
						"He will get you started");
					setIntroStage(player, TALKED_TO_RADIMUS);
				} else {
					say(script, "Can I do the odyssey again?");
					npcsay(script, "Certainly!",
						"You may start it again by speaking to your goblin friend in the garden",
						"You two seem to make quite the team");
					// We won't set the intro stage here, that way the player can't pick up Biggum the OG way
				}
				break;
			case TALKED_TO_RADIMUS:
				npcsay(script, "You should go and talk to Siegfried upstairs",
					"He will get you started");
				break;
			case MET_BIGGUM:
				npcsay(script, "Hope everything is going well with your quest!");
				break;
			case IN_PROGRESS:
				// We've already checked if the player has biggum and if the tier is completed
				int currentTier = getCurrentTier(player);
				int newTier;
				switch (currentTier) {
					case 9:
						newTier = 10;
						assignNewTier(script, player, newTier);
						npcsay(script, "You have come far, legend!",
							"You're on the final leg of this long voyage");
						if (getPrestige(player) < 1) {
							say(script, "Well this gobli--");
							biggumSay(script, player, "Shhh, dumb human not talk about Biggum!");
						}
						npcsay(script, "I shall send you on your last few missions myself",
							"For now, you must go kill");
						npcsay(script, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
						npcsay(script, "First though, take this",
							"I'm sure it will help");
						giveRewards(script, player, npc);
						npcsay(script, "Return to me when you are done");
						break;
					case 10:
						newTier = 11;
						assignNewTier(script, player, newTier);
						npcsay(script, "Ah, back at last!",
							"Let's make it a bit more challenging for you, shall we?",
							"You now have to kill");
						npcsay(script, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
						npcsay(script, "And of course return to me once completed");
						break;
					case 11:
						newTier = 12;
						assignNewTier(script, player, newTier);
						npcsay(script, "I am beginning to believe we shall see this to the end, my friend!",
							"Your final mission is to kill");
						npcsay(script, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
						npcsay(script, "Come back when it's done, and you will have your reward");
						break;
					case 12:
						assignNewTier(script, player, 13);
						npcsay(script, "You've done it!",
							"You've truly earned your place in the halls of legend",
							"Though I must confess, I have one last thing for you to do",
							"There is one savage beast yet left to kill",
							"You must go kill...",
							"The three-headed dragon of Jarn!",
							"...",
							"Hahaha, I speak merely in jest",
							"That foul creature was killed by Arrav ages ago",
							"There is however a beast in the depths of the wilderness",
							"It is known as the king black dragon",
							"Kill this monster once, and you will be done");
						say(script, "I certainly hope so...");
						break;
					case 13:
						npcsay(script, "Well done, legend!",
							"You've completed the combat odyssey!",
							"As promised, a reward truly fit for a legend",
							"As a matter of fact, you will get to pick between two",
							"Dragon Plate Mail Legs or a Dragon Plated Skirt");
						int choice = multi(script, "Dragon Plate Mail Legs", "Dragon Plated Skirt");
						if (choice == -1) return;
						int itemToGive = -1;
						if (choice == 0) {
							itemToGive = ItemId.DRAGON_PLATE_MAIL_LEGS.id();
						} else {
							itemToGive = ItemId.DRAGON_PLATED_SKIRT.id();
						}
						npcsay(script, "Here you are",
							"You truly deserve them");

						// We will remove these now so that the player can't use exploits to get another item.
						// Removing these allows the player to repeat the odyssey.
						player.getCache().remove("co_tier_progress", "combat_odyssey");

						give(script, itemToGive, 1);
						mes(script, "Radimus gives you your reward");
						delay(script, 3);
						if (getPrestige(player) < 1) {
							biggumSay(script, player, "Biggum join human on big long killing spree",
								"Biggum complete quest Radimus gave",
								"Biggum legend now as Radimus promise");
							mes(script, "Radimus looks surprised");
							delay(script, 3);
							npcsay(script, "You actually managed to kill one of everything?",
								"The legends guild has never had a goblin before",
								"But I suppose it's only fair if you completed such a hard quest");
							say(script, "Uhh...",
								"Biggum actually didn't do any killing...",
								"It was-");
							npcsay(script, "Congratulations, Biggum Flodrot!",
								"The legends guild welcomes you as its newest member");
							say(script, "Well, whatever I guess...");
							remove(script, ItemId.BIGGUM_FLODROT.id(), 1);
							mes(script, "Biggum scampers away");
							delay(script, 3);
							mes(script, "Probably to go retrieve his very own Cape of legends");
							delay(script, 3);
						} else {
							npcsay(script, "And I haven't forgotten about you, Biggum!",
								"Now that you are a member of the Legend's Guild...",
								"...I will offer you the same reward",
								"Here is your very own pair of dragon plate legs!");
							mes(script, "Radimus presents Biggum with his reward");
							delay(script, 3);
							biggumSay(script, player, "Biggum off to trade reward for delicious chicken",
								"Human speak to Biggum to do big long killing spree again",
								"See ya chump");
							remove(script, ItemId.BIGGUM_FLODROT.id(), 1);
							mes(script, "Biggum scampers away");
							delay(script, 3);
						}
						int prestige = incrementPrestige(player);
						player.playerServerMessage(MessageType.QUEST, "@gre@You have completed the Odyssey " + prestige + (prestige > 1 ? " times!" : " time!"));
						player.playerServerMessage(MessageType.QUEST, "@gre@Speak to Radimus if you'd like to do the Odyssey again");
						break;
				}
				break;
		}
	}

	private void directToTierMaster(Script script, Player player) {
		int currentTier = getCurrentTier(player);
		switch (currentTier) {
			case 0:
				biggumSay(script, player, "Speak to goblin generals of north Fallington");
				break;
			case 1:
				biggumSay(script, player, "Speak to Thormac the wizzy");
				break;
			case 2:
				biggumSay(script, player, "Speak to ogre Grew of feldip hills");
				break;
			case 3:
			case 4:
				biggumSay(script, player, "Speak to sinister dark mage man in west Ardington");
				break;
			case 5:
			case 6:
				biggumSay(script, player, "Speak to small dumb gnome Hazelmere");
				break;
			case 7:
				biggumSay(script, player, "Speak to Sigbert adventure man");
				break;
			case 8:
				biggumSay(script, player, "Speak to big hero Achetties");
				break;
			case 9:
			case 10:
			case 11:
			case 12:
				if (getPrestige(player) < 1) {
					biggumSay(script, player, "Go speak to Radimus, but not talk about Biggum!");
				} else {
					biggumSay(script, player, "Go speak to Radimus");
				}
				break;
			case 13:
				biggumSay(script, player, "Go claim big shiny reward from Radimus");
				break;
		}
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		mes(script, "Biggum Flodrot drops to the ground and scampers away");
		delay(script, 3);
		if (getPrestige(player) >= 1) {
			mes(script, "He has likely gone back to the Legend's Guild courtyard");
		} else {
			mes(script, "You can probably find him where you first met");
		}
		remove(script, ItemId.BIGGUM_FLODROT.id(), 1);
	}

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return item.getCatalogId() == ItemId.BIGGUM_FLODROT.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc npc) {
		// Double-check the Npc we've killed is the one we're currently tasked with
		int[] taskNpcs = getTaskNpcs(player);
		if (taskNpcs == null || taskNpcs.length == 0) {
			return;
		}
		if (DataConversions.inArray(taskNpcs, npc.getID())) {
			incrementTaskKills(player);
			int currentTask = getCurrentTask(player);

			// If we've killed enough NPCs and the task hasn't already been marked completed, we will do so
			if (isTaskCompleted(player) && !isTaskAlreadyComplete(player, currentTask)) {
				completeTask(player, currentTask);
				player.message("@gre@You hear Biggum trying to get your attention from your backpack");
				Functions.thinkbubble(script, new Item(ItemId.BIGGUM_FLODROT.id()));
			}
		}
	}

	@Override
	public boolean blockKillNpc(Player player, Npc npc) {
		int[] taskNpcs = getTaskNpcs(player);
		if (taskNpcs == null || taskNpcs.length == 0) {
			return false;
		}
		return DataConversions.inArray(taskNpcs, npc.getID());
	}

	private void developerOptions(Script script, Player modPlayer, Player targetPlayer) {
		Tier tierData = targetPlayer.getWorld().getCombatOdyssey().getTier(getCurrentTier(targetPlayer));
		if (tierData == null) {
			biggumSay(script, modPlayer, 0, "Other human is not doing the Odyssey");
			return;
		}
		Task taskData = tierData.getTask(getCurrentTask(targetPlayer));
		if (taskData == null) {
			biggumSay(script, modPlayer, 0, "Other human is not doing the Odyssey");
			return;
		}

		int devOption = multi(script, false,
			"Set 1 kill away from task completion",
			"Mark task as complete",
			"Mark current tier as complete",
			"Complete the Odyssey");
		if (devOption >= 0 && devOption <= 3) {
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(modPlayer, "biggum", targetPlayer, "developer", "option", devOption);
		}

		if (devOption == 0) {
			int taskKills = taskData.getKills();
			int newKills = taskData.getKills() - 1;
			updateCurrentTaskInfo(targetPlayer, newKills, CURRENT_KILLS);
			if (modPlayer != targetPlayer) {
				biggumSay(script, modPlayer, 0, "Other human has been set to " + newKills + "/" + taskKills);
			}
			biggumSay(script, targetPlayer, "Human has been set to " + newKills + "/" + taskKills);
		} else if (devOption == 1) {
			// Update the killcount to the goal
			updateCurrentTaskInfo(targetPlayer, taskData.getKills(), CURRENT_KILLS);
			// Mark the task as complete within the tier
			completeTask(targetPlayer, taskData.getTaskId());
			if (modPlayer != targetPlayer) {
				biggumSay(script, modPlayer, 0, "Other human's task now complete");
			}
			biggumSay(script, targetPlayer, "Task complete",
				"Speak to Biggum for next task");
		} else if (devOption == 2) {
			// Make sure the current task is complete, otherwise this could mess with some stuff
			updateCurrentTaskInfo(targetPlayer, taskData.getKills(), CURRENT_KILLS);
			// Do the math to mark the tier as complete
			targetPlayer.getCache().store("co_tier_progress", (long)(Math.pow(2, tierData.getTotalTasks()) - 1));
			if (modPlayer != targetPlayer) {
				biggumSay(script, modPlayer, 0, "Biggum has marked other human's tier as complete");
			}
			biggumSay(script, targetPlayer, "Biggum has marked tier completed",
				"Speak to Biggum to know where to go next");
		} else if (devOption == 3) {
			// Skip ahead to tier 13 and mark it as complete
			updateCurrentTaskInfo(targetPlayer, 13, CURRENT_TIER);
			updateCurrentTaskInfo(targetPlayer, 0, CURRENT_TASK);
			updateCurrentTaskInfo(targetPlayer, 1, CURRENT_KILLS);
			targetPlayer.getCache().store("co_tier_progress", 1);
			if (modPlayer != targetPlayer) {
				biggumSay(script, modPlayer, 0, "Biggum has marked the final tier as completed for other human");
			}
			biggumSay(script, targetPlayer, "Human has now completed final tier",
				"Speak to Biggum to know where to go next");
		}
	}

	@Override
	public void onUsePlayer(Script script, Player player, Player otherPlayer, Item item) {
		// staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		if (player.isMod() && fastrsc.content.api.util.StaffRank.item(player, "biggum")) {
			developerOptions(script, player, otherPlayer);
		}
	}

	@Override
	public boolean blockUsePlayer(Player player, Player otherPlayer, Item item) {
		// staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		return item.getCatalogId() == ItemId.BIGGUM_FLODROT.id() && player.isMod() && fastrsc.content.api.util.StaffRank.item(player, "biggum");
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (!command.equalsIgnoreCase("talk")) return;

		// If we're still in the intro, we will just direct the player to the first tiermaster
		if (getIntroStage(player) == MET_BIGGUM) {
			say(script, "Where should we start?");
			biggumSay(script, player, "Go talk with goblin generals in village of north Fallington",
				"They tell big dumb human what first things to kill");
			return;
		}

		// Next we want to check if the player has completed their task
		if (isTaskCompleted(player)) {
			// If they have, and they're done with the entire tier, we want to direct them to the next
			// tier master so they can get their next set of tasks.
			if (isTierCompleted(player)) {
				biggumSay(script, player, "Human has finished all tasks");
				directToTierMaster(script, player);
			} else {
				// If the player hasn't finished the tier, we'll just give them a new task within the tier.
				assignNewTask(script, player);

				Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
				if (tierData == null) return;
				Task newTaskData = tierData.getTask(getCurrentTask(player));
				if (newTaskData == null) return;

				biggumSay(script, player, "Human done here",
					"Now kill " + newTaskData.getKills() + " " + newTaskData.getDescription());
			}
			return;
		}

		// If the player hasn't completed their task, we assume they're still on a task
		// (Biggum will be removed from the player at the end of the odyssey, so the player can't have
		// Biggum without a task)
		// We'll check for it anyway though. We don't want to check for this up top, because the player doesn't
		// get the co_tier_progress value until after they get their first task.
		if (!player.getCache().hasKey("combat_odyssey")
			|| !player.getCache().hasKey("co_tier_progress")) {
			biggumSay(script, player, "Human is not doing combat odyssey!",
				"What is Biggum sticking around for?");
			remove(script, ItemId.BIGGUM_FLODROT.id(), 1);
			mes(script, "Biggum jumps out of your backpack and scampers away");
			return;
		}

		Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
		if (tierData == null) return;
		Task taskData = tierData.getTask(getCurrentTask(player));
		if (taskData == null) return;

		int option;
		// staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		if (player.isDev() && fastrsc.content.api.util.StaffRank.item(player, "biggum") && getIntroStage(player) == IN_PROGRESS) {
			option = multi(script, false,
				"What is my current task?",
				"What can you tell me about my current task?",
				"What tasks do I have left to do?",
				"Show me developer options");
		} else {
			option = multi(script, "What is my current task?",
				"What can you tell me about my current task?",
				"What tasks do I have left to do?");
		}

		if (option == 0) {
			say(script, "What is my current task?");
			int currentKills = getCurrentKills(player);
			biggumSay(script, player, "Human needs to kill " + taskData.getKills() + " " + taskData.getDescription());
			if (currentKills > 0) {
				biggumSay(script, player, "Human has already killed " + currentKills);
			}
		} else if (option == 1) {
			say(script, "What can you tell me about my current task?");
			if (getPrestige(player) > 0) {
				if (taskData.getDescription().equalsIgnoreCase("Pit Scorpions")) {
					biggumSay(script, player, "Biggum has tried these in many goblin foods",
						"Very crunchy but not very spicy");
					return;
				} else if (taskData.getDescription().equalsIgnoreCase("Shadow Warriors")) {
					biggumSay(script, player, "Biggum bonked one of these and only got a broken shield",
						"Biggum traded it for delicious chicken",
						"Best day ever");
					return;
				}
			}
			biggumSay(script, player, taskData.getMonsterInfoDialog());
		} else if (option == 2) {
			say(script, "What tasks do I have left to do?");
			StringBuilder tasksRemaining = new StringBuilder();
			tasksRemaining.append("@yel@Human still has to kill @whi@ % % ");
			boolean firstTask = true;
			for (Task task : tierData.getTasks()) {
				if (isTaskAlreadyComplete(player, task.getTaskId())) {
					continue;
				}

				if (!firstTask) {
					tasksRemaining.append(", ");
				}

				firstTask = false;

				if (task.getTaskId() == getCurrentTask(player)) {
					tasksRemaining.append(task.getKills() - getCurrentKills(player));
				} else {
					tasksRemaining.append(task.getKills());
				}
				tasksRemaining.append(" ");
				tasksRemaining.append(task.getDescription());
			}

			ActionSender.sendBox(player, tasksRemaining.toString(), true);
		// staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		} else if (option == 3 && player.isDev() && fastrsc.content.api.util.StaffRank.item(player, "biggum")) {
			developerOptions(script, player, player);
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.BIGGUM_FLODROT.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() != NpcId.BIGGUM_FLODROT.id()) return;

		// If the player hasn't completed the Odyssey before, or they're holding Biggum,
		// they shouldn't be able to see or talk to him.
		if (getPrestige(player) < 1 || ifheld(script, ItemId.BIGGUM_FLODROT.id(), 1)) {
			if (player.isAdmin()) {
				// Admins can still see Biggum
				say(script, "Hello!");

				if (ifheld(script, ItemId.BIGGUM_FLODROT.id(), 1)) {
					npcsay(script, "What does human want?",
						"We should go kill many things");
					say(script, "Wait...",
						"How are you standing here");
					npcsay(script, "What does human mean?");
					say(script, "How are you standing here in this courtyard...",
						"...while you're also in my backpack?");
					mes(script, "The bass drops as you open your backpack to show Biggum to Biggum");
					delay(script, 3);
					npcsay(script, "Wha-",
						"Nooooo",
						"noooo",
						"This isn't right",
						"Go away!");
					mes(script, "Biggum looks like his mind is going to explode");
					delay(script, 3);
					return;
				}

				final int stage = getIntroStage(player);
				if (stage == NOT_STARTED || stage == TALKED_TO_RADIMUS) {
					// Player has never met Biggum
					npcsay(script, "Why human talking to Biggum?",
						"Biggum doesn't know human");
					say(script, "Why is a goblin wearing a legend's cape?");
				} else {
					npcsay(script, "What does human want?",
						"We should go kill many things");
					say(script, "Why are you wearing a legend's cape?");
				}
				npcsay(script, "Biggum isn't wearing a legend's-");
				mes(script, "Biggum looks around to his back and notices his cape");
				delay(script, 3);
				npcsay(script, "Biggum does not know",
					"Biggum is not member of guild");
				mes(script, "Biggum stares past you, looking very confused");
			}
			return;
		}

		if (getIntroStage(player) == IN_PROGRESS || getIntroStage(player) == MET_BIGGUM) {
			say(script, "Are you ready to continue?");
			npcsay(script, "Yes yes");
			mes(script, "Biggum hops into your backpack");
			give(script, ItemId.BIGGUM_FLODROT.id(), 1);
			return;
		}

		int option = multi(script, "What happened to your cape?",
			"You kinda cheated to get into the legends guild, didn't you?",
			"Let's do Radimus' odyssey again");
		if (option == 0) {
			npcsay(script, "Wha? Oh...",
				"Biggum tore hole on accident",
				"While fighting... dragon!",
				"Yes that's right, Biggum fight big scary dragon",
				"Also made Biggum's cape dirty");
		} else if (option == 1) {
			say(script, "You didn't do any of the kills");
			npcsay(script, "Biggum help big dumb human do all kills",
				"Even if Biggum not swing the sword himself",
				"Biggum legendary at making sure things dead");
			say(script, "I suppose",
				"But Radimus thinks you did it on your own");
			npcsay(script, "Biggum big famous goblin legend now",
				"Could easily do it himself",
				"Now leave Biggum alone, not want to talk more nonsense");
		} else if (option == 2) {
			npcsay(script, "Yes yes",
				"Biggum always ready for big long adventure",
				"First go speak with generals of village of north Fallington");
			mes(script, "Biggum hops into your backpack");
			give(script, ItemId.BIGGUM_FLODROT.id(), 1);
			setIntroStage(player, MET_BIGGUM);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.BIGGUM_FLODROT.id();
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		Item otherItem;
		if (item1.getCatalogId() == ItemId.BIGGUM_FLODROT.id()) {
			otherItem = item2;
		} else if (item2.getCatalogId() == ItemId.BIGGUM_FLODROT.id()) {
			otherItem = item1;
		} else {
			return;
		}

		biggumSay(script, player, "Biggum's favourite!");
		mes(script, "Biggum gobbles up the meat quickly");
		remove(script, otherItem.getCatalogId(), 1);
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		Item otherItem;
		if (item1.getCatalogId() == ItemId.BIGGUM_FLODROT.id()) {
			otherItem = item2;
		} else if (item2.getCatalogId() == ItemId.BIGGUM_FLODROT.id()) {
			otherItem = item1;
		} else {
			return false;
		}

		return DataConversions.inArray(biggumFavoriteFood, otherItem.getCatalogId());
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		npcsay(script, "Biggum's favourite!");
		mes(script, "Biggum gobbles up the meat quickly");
		remove(script, item.getCatalogId(), 1);
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.BIGGUM_FLODROT.id() && DataConversions.inArray(biggumFavoriteFood, item.getCatalogId());
	}

	public static void giveRewards(Script script, Player player, Npc npc) {
		Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
		if (tierData == null) return;

		for (Pair<Integer, Integer> reward : tierData.getRewards()) {
			int itemId = reward.getKey();
			int amount = reward.getValue();
			String itemName = new Item(itemId).getDef(player.getWorld()).getName();
			String npcName = npc.getDef().getName();

			give(script, reward.getKey(), reward.getValue());
			mes(script, npcName + " hands you " + amount + " " + itemName);
			delay(script, 3);
		}
	}

	private static int[] getTaskNpcs(Player player) {
		Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
		if (tierData == null) return null;
		Task taskData = tierData.getTask(getCurrentTask(player));
		if (taskData == null) return null;
		return taskData.getNpcIds();
	}

	public static int getCurrentTierMasterId(Player player) {
		Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
		if (tierData == null) return -1;

		return tierData.getTierMasterId();
	}

	/**
	 * Determines if the killcount has been achieved for the current task
	 * @param player
	 * @return True if the killcount has been satisfied, false otherwise
	 */
	public static boolean isTaskCompleted(Player player) {
		Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
		if (tierData == null) return false;
		Task taskData = tierData.getTask(getCurrentTask(player));
		if (taskData == null) return false;

		return getCurrentKills(player) >= taskData.getKills();
	}

	public static void incrementTaskKills(Player player) {
		updateCurrentTaskInfo(player, getCurrentTaskInfo(player, CURRENT_KILLS) + 1, CURRENT_KILLS);
	}

	/**
	 * Assigns a new tier of tasks and a new task within that new tier to the player
	 * @param player
	 * @param tierId The tier
	 */
	public static void assignNewTier(Script script, Player player, int tierId) {
		updateCurrentTaskInfo(player, tierId, CURRENT_TIER);
		resetTierProgress(player);
		assignNewTask(script, player);
	}

	/**
	 * Assigns a new, random task within the specified tier
	 * @param player
	 */
	public static void assignNewTask(Script script, Player player) {
		int tierId = getCurrentTier(player);

		Tier tierData = player.getWorld().getCombatOdyssey().getTier(tierId);
		if (tierData == null) return;

		// Try to get a new task
		int newTaskId = DataConversions.random(script, 0, tierData.getTotalTasks() - 1);
		ArrayList<Integer> triedTasks = new ArrayList<Integer>();

		// If the player has already done this task, we need to keep looping until we get one we haven't done yet
		while (isTaskAlreadyComplete(player, newTaskId)) {
			triedTasks.add(newTaskId);

			// We should never reach this. We should always check if the tier is complete before trying to assign a new task within the tier.
			if (triedTasks.size() == tierData.getTotalTasks()) {
				return;
			}

			// Grab a new, random task. One that we haven't tried yet
			do {
				newTaskId = DataConversions.random(script, 0, tierData.getTotalTasks() - 1);
			} while (triedTasks.contains(newTaskId));
		}

		updateCurrentTaskInfo(player, newTaskId, CURRENT_TASK);
	}

	/**
	 * Marks the current task within the tier as completed
	 * @param player
	 * @param taskId The task to mark complete
	 */
	private static void completeTask(Player player, int taskId) {
		long tierProgress = player.getCache().getLong("co_tier_progress");
		long newProgress = tierProgress | (1L << taskId);
		player.getCache().store("co_tier_progress", newProgress);
	}

	/**
	 * Determines if all the tasks in the current tier have been completed
	 * @param player
	 * @return True if all the tasks have been completed, false otherwise
	 */
	public static boolean isTierCompleted(Player player) {
		if (!player.getCache().hasKey("co_tier_progress")) {
			return false;
		}

		Tier tierData = player.getWorld().getCombatOdyssey().getTier(getCurrentTier(player));
		if (tierData == null) return false;

		int totalTasks = tierData.getTotalTasks();
		long currentTaskProgress = player.getCache().getLong("co_tier_progress");

		return currentTaskProgress == (long)(Math.pow(2, totalTasks) - 1);
	}

	/**
	 * Checks to see if a task has already been completed so that it won't be assigned again
	 * @param player
	 * @param taskId The task to check
	 * @return True if the task has been completed already, false otherwise
	 */
	private static boolean isTaskAlreadyComplete(Player player, int taskId) {
		if (!player.getCache().hasKey("co_tier_progress")) {
			return false;
		}

		long tierProgress = player.getCache().getLong("co_tier_progress");
		return (tierProgress & (1L << taskId)) != 0;
	}

	private static void resetTierProgress(Player player) {
		player.getCache().store("co_tier_progress", 0);
	}

	private static void updateCurrentTaskInfo(Player player, int newValue, int save) {
		switch (save) {
			case CURRENT_TIER:
				player.getCache().store("combat_odyssey", newValue + ":-1:0");
				break;
			case CURRENT_TASK:
				player.getCache().store("combat_odyssey", getCurrentTier(player) + ":" + newValue + ":0");
				break;
			case CURRENT_KILLS:
				player.getCache().store("combat_odyssey", getCurrentTier(player) + ":" + getCurrentTask(player) + ":" + newValue);
				break;
		}
	}

	public static int getCurrentTier(Player player) {
		return getCurrentTaskInfo(player, CURRENT_TIER);
	}

	public static int getCurrentTask(Player player) {
		return getCurrentTaskInfo(player, CURRENT_TASK);
	}

	public static int getCurrentKills(Player player) {
		return getCurrentTaskInfo(player, CURRENT_KILLS);
	}

	/**
	 * Retrieve the player's current task info from the cache
	 * @param player
	 * @param retrieve Which data to retrieve.
	 *                 0: The current tier
	 *                 1: The current task
	 *                 2: The current killcount
	 * @return The queried information regarding the player's current task
	 */
	private static int getCurrentTaskInfo(Player player, int retrieve) {
		if (!player.getCache().hasKey("combat_odyssey")) {
			return -1;
		}

		String currentTaskInfo = player.getCache().getString("combat_odyssey");
		String[] data = currentTaskInfo.split(":");
		if (data.length < 3) {
			return -1;
		}
		return Integer.parseInt(data[retrieve]);
	}

	/**
	 * Returns the stage of the Odyssey. If we aren't in the intro,
	 * the parseInt function will throw an error and the function will return -1
	 * @param player
	 * @return The current stage of the Odyssey intro
	 */
	public static int getIntroStage(Player player) {
		if (!player.getCache().hasKey("combat_odyssey")) {
			return 0;
		}

		try {
			String value = player.getCache().getString("combat_odyssey");
			return Integer.parseInt(value);
		} catch (NumberFormatException ex) {
			return IN_PROGRESS;
		}
	}

	private static void setIntroStage(Player player, Integer stage) {
		player.getCache().store("combat_odyssey", stage.toString());
	}

	/**
	 * Special function for handling dialog for Biggum. Default delay of 5 ticks between messages.
	 * Ensures his dialog will remain in the Quest history tab
	 * @param player The player
	 * @param message The message(s) for Biggum to say
	 */
	public static void biggumSay(Script script, Player player, String... message) {
		biggumSay(script, player, 5, message);
	}

	/**
	 * Special function for handling dialog for Biggum
	 * Ensures his dialog will remain in the Quest history tab
	 * @param player The player
	 * @param tickDelay The delay between Biggum's messages
	 * @param message The message(s) for Biggum to say
	 */
	public static void biggumSay(Script script, Player player, int tickDelay, String... message) {
		for (String mes : message) {
			player.playerServerMessage(MessageType.QUEST, "@yel@Biggum Flodrot: " + mes);
			delay(script, tickDelay);
		}
	}

	public static int getPrestige(Player player) {
		if (!player.getCache().hasKey("co_prestige")) {
			return 0;
		}
		return player.getCache().getInt("co_prestige");
	}

	/**
	 * Adds one to the player's current Odyssey Prestige and returns the new value
	 * @param player
	 * @return The new Odyssey Prestige for the player
	 */
	private static int incrementPrestige(Player player) {
		int newPrestige = getPrestige(player) + 1;
		player.getCache().set("co_prestige", newPrestige);
		return newPrestige;
	}
}
