package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface EscapeNpcTrigger {
	/**
	 * Called when a player runs from npc
	 *
	 * @param player
	 * @param npc
	 */
	void onEscapeNpc(Script script, Player player, Npc npc);
	/**
	 * Return true if you wish to prevent a user from running from npc
	 */
	boolean blockEscapeNpc(Player player, Npc npc);
}
