package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface SpellNpcTrigger {
	void onSpellNpc(Script script, Player player, Npc npc);
	/**
	 * Return true if you wish to prevent a user from ranging a player
	 */
	boolean blockSpellNpc(Player player, Npc npc);
}
