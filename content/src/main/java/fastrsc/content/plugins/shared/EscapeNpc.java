package fastrsc.content.plugins.shared;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.EscapeNpcTrigger;
import fastrsc.content.runtime.Script;

public class EscapeNpc implements EscapeNpcTrigger {
	@Override
	public void onEscapeNpc(Script script, Player player, Npc npc) {
		// nothing to do
	}

	@Override
	public boolean blockEscapeNpc(Player player, Npc npc) {
		return false;
	}
}
