package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.quests.free.PeelingTheOnion;
import fastrsc.content.api.plugins.triggers.OpNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.plugins.custom.quests.members.RuneMysteries;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;



public class Sedridor implements TalkNpcTrigger, OpNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (handlePeelingTheOnion(script, player, npc)) {
			return;
		}

		npcsay(script, player,npc,"Welcome, adventurer, to the world-renowned Wizards' Tower",
			"How many I help you?");

		ArrayList<String> menu = new ArrayList<>();
		// option 0
		menu.add("Nothing, thanks. I'm just looking around");

		// option 1
		if (config(script).WANT_RUNECRAFT && player.getQuestStage(Quests.RUNE_MYSTERIES) == -1)
			menu.add("Teleport me to the rune stone mine");
		else if (config(script).WANT_RUNECRAFT && player.getQuestStage(Quests.RUNE_MYSTERIES) < 2)
			menu.add("What are you doing down here?");
		else
			menu.add("Rune Mysteries");

		// option 2
		boolean isRuneMysteries = true;
		if (config(script).WANT_RUNECRAFT && player.getQuestStage(Quests.RUNE_MYSTERIES) == 1) {
			menu.add("I'm looking for the head wizard.");
		} else if (config(script).WANT_CUSTOM_QUESTS) {
			isRuneMysteries = false;
			switch(player.getQuestStage(Quests.PEELING_THE_ONION)) {
				case PeelingTheOnion.STATE_NOT_BEGUN:
					if (config(script).WANT_RUNECRAFT && player.getQuestStage(Quests.RUNE_MYSTERIES) == -1) {
						menu.add("Do you have any other quests for me?");
					} else {
						menu.add("Do you have anything you need doing?");
					}
					break;
				case PeelingTheOnion.STATE_STARTED_QUEST_WITH_KRESH:
					menu.add("Have you been sending people to bother an ogre?");
					break;
				case PeelingTheOnion.STATE_STARTED_QUEST_WITH_SEDRIDOR:
				case PeelingTheOnion.STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE:
					menu.add("What was I supposed to do again?");
					break;
				case PeelingTheOnion.STATE_STARTED_QUEST_WITH_SEDRIDOR_CONFRONTED_KRESH:
					menu.add("I've been to see the ogre");
					break;
				case PeelingTheOnion.STATE_PLAYER_CONSIDERS_OGRE:
					menu.add("I've reconsidered and I'm ready to become an ogre...");
					break;
				default:
					isRuneMysteries = true;
			}
		}

		int choice = multi(script, player,npc, menu.toArray(new String[menu.size()]));
		if (choice <= 0) return;
		if (isRuneMysteries || choice == 1) {
			RuneMysteries.sedridorDialog(script, player, npc, choice);
		} else {
			PeelingTheOnion.sedridorDialogue(script, player, npc);
		}
	}

	private boolean handlePeelingTheOnion(Script script, Player player, Npc npc) {
		if (config(script).WANT_CUSTOM_QUESTS && player.getQuestStage(Quests.PEELING_THE_ONION) >= PeelingTheOnion.STATE_A_NEW_OGRE) {
			PeelingTheOnion.sedridorDialogue(script, player, npc);
			return true;
		}
		if (player.getCache().hasKey("sedridor_post_kresh_quest_dialogue")) {
			player.getCache().remove("sedridor_post_kresh_quest_dialogue");
			PeelingTheOnion.sedridorDialogue(script, player, npc);
			return true;
		}
		return false;
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.SEDRIDOR.id();
	}

	@Override
	public void onOpNpc(Script script, Player player, Npc npc, String command) {
		Npc sedridor = player.getWorld().getNpc(npc.getID(),
			player.getX() - 2, player.getX() + 2,
			player.getY() - 2, player.getY() + 2);
		if (sedridor == null) return;
		RuneMysteries.sedridorDialog(script, player,npc, 0);
	}

	@Override
	public boolean blockOpNpc(Player player, Npc npc, String command) {
		return (npc.getID() == NpcId.SEDRIDOR.id() &&
			player.getConfig().WANT_RUNECRAFT &&
			player.getQuestStage(Quests.RUNE_MYSTERIES) == Quests.QUEST_STAGE_COMPLETED &&
			command.equalsIgnoreCase("teleport"));
	}
}
