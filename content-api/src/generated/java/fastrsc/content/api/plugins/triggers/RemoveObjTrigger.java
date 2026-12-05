package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.struct.UnequipRequest;
import fastrsc.content.runtime.Script;

public interface RemoveObjTrigger {
	void onRemoveObj(Script script, Player player, Integer invIndex, UnequipRequest request);
	/**
	 * Return true if you wish to prevent a user from unwielding an item
	 */
	boolean blockRemoveObj(Player player, Integer invIndex, UnequipRequest request);
}
