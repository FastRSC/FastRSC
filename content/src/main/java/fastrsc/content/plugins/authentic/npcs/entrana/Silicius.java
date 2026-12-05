package fastrsc.content.plugins.authentic.npcs.entrana;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Silicius implements TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (n.getID() == NpcId.SILICIUS.id()) {
			npcsay(script, player,n,
				"The monks of Entrana are always in need of vials",
				"You can help us by making vials in this very room",
				"If you do, I will automatically trade you bank notes for them");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SILICIUS.id();
	}

}

