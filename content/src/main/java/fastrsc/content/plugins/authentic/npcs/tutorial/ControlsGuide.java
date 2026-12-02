package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class ControlsGuide implements TalkNpcTrigger {
	/**
	 * Tutorial island second room guide
	 */
	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Hello I'm here to tell you more about the game's controls",
			"Most of your options and character information",
			"can be accesed by the menus in the top right corner of the screen",
			"moving your mouse over the map icon",
			"which is the second icon from the right",
			"gives you a view of the area you are in",
			"clicking on this map is an effective way of walking around",
			"though if the route is blocked, for example by a closed door",
			"then your character won't move",
			"Also notice the compass on the map which may be of help to you");
		say(script, player, n, "Thankyou for your help");
		npcsay(script, player, n, "Now carry on to speak to the combat instructor");
		if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") < 15)
			player.getCache().set("tutorial", 15);
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.CONTROLS_GUIDE.id();
	}

}
