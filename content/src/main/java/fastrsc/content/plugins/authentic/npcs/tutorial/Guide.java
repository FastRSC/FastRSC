package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Guide implements TalkNpcTrigger {
	/**
	 * Tutorial island guide first room
	 */
	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {

		npcsay(script, player, n, "Welcome to the world of runescape",
			"My job is to help newcomers find their feet here");
		say(script, player, n, "Ah good, let's get started");
		npcsay(script, player, n, "when speaking to characters such as myself",
			"Sometimes options will appear in the top left corner of the screen",
			"left click on one of them to continue the conversation");
		int menu = multi(script, player, n, "So what else can you tell me?", "What other controls do I have?");
		if (menu != -1) {
			npcsay(script, player, n, "I suggest you go through the  door now",
					"There are several guides and advisors on the island",
					"Speak to them",
					"They will teach you about the various aspects of the game");
			ActionSender.sendBox(player, "Use the quest history tab at the bottom of the screen to reread things said to you by ingame characters", false);
			if (!player.getCache().hasKey("tutorial") || player.getCache().getInt("tutorial") < 10)
				player.getCache().set("tutorial", 10);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GUIDE_STARTING.id();
	}

}
