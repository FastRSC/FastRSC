package fastrsc.content.plugins.authentic.npcs.lumbridge;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Hans implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.HANS.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Hello what are you doing here?");
		int option = multi(script, player, n, "I'm looking for whoever is in charge of this place",
			"I have come to kill everyone in this castle", "I don't know. I'm lost. Where am I?");
		if (option == 0)
			npcsay(script, player, n, "Sorry, I don't know where he is right now");
		else if (option == 1)
			npcsay(script, player, n, "HELP HELP!");
		else if (option == 2)
			npcsay(script, player, n, "You are in Lumbridge Castle");

	}

}
