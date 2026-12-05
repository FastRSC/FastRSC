package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface UseLocTrigger {
	/**
	 * Called when a user uses an inventory item on an game object
	 */
	void onUseLoc(Script script, Player player, GameObject gameObject, Item item);
	/**
	 * Return true to prevent a user when he uses an inventory item on an game object
	 */
	boolean blockUseLoc(Player player, GameObject gameObject, Item item);
}
