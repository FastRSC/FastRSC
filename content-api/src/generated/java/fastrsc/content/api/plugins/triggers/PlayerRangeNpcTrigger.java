package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface PlayerRangeNpcTrigger {
	void onPlayerRangeNpc(Script script, Player player, Npc npc);
	/**
	 * Return true if you wish to prevent a user from ranging a player
	 */
	boolean blockPlayerRangeNpc(Player player, Npc npc);
}
