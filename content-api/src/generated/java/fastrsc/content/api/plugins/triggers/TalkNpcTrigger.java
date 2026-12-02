package fastrsc.content.api.plugins.triggers;


import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface TalkNpcTrigger {
	/**
	 * Called when a player talks to a npc
	 *
	 * @param player
	 * @param npc
	 */
	void onTalkNpc(Script script, Player player, Npc npc);
	/**
	 * Return true to block a player from talking to a npc
	 */
	boolean blockTalkNpc(Player player, Npc npc);
}
