package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface UsePlayerTrigger {
	void onUsePlayer(Script script, Player player, Player otherPlayer, Item item);
	boolean blockUsePlayer(Player player, Player otherPlayer, Item item);
}
