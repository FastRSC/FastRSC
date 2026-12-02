package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface UseInvTrigger {
	void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2);
	boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2);
}
