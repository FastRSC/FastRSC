package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface UseNpcTrigger {
	void onUseNpc(Script script, Player player, Npc npc, Item item);
	boolean blockUseNpc(Player player, Npc npc, Item item);
}
