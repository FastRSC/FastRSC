package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface OpNpcTrigger {
	void onOpNpc(Script script, Player player, Npc npc, String command);
	boolean blockOpNpc(Player player, Npc npc, String command);
}
