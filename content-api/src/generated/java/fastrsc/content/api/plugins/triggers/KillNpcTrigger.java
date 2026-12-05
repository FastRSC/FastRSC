package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface KillNpcTrigger {
	void onKillNpc(Script script, Player player, Npc npc);
	/**
	 * Return true to prevent the default action on a npcs death (no loot) //yeah. well. i still think it should control whole death.
	 */
	boolean blockKillNpc(Player player, Npc npc);
}
