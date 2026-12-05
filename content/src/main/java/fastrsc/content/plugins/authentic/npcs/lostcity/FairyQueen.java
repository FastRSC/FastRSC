package fastrsc.content.plugins.authentic.npcs.lostcity;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class FairyQueen implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.FAIRY_QUEEN.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.FAIRY_QUEEN.id()) {
			int menu = multi(script, player, n, "How do crops and such survive down here?",
				"What's so good about this place?");
			if (menu == 0) {
				say(script, player, n, "Surely they need a bit of sunlight?");
				npcsay(script, player, n, "Clearly you come from a plane dependant on sunlight",
					"Down here the plants grow in the aura of faerie");
			} else if (menu == 1) {
				npcsay(script, player, n, "Zanaris is a meeting point of cultures",
					"those from many worlds converge here to exchange knowledge and goods");
			}
		}
	}
}
