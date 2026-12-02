package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.struct.EquipRequest;
import fastrsc.content.runtime.Script;

public interface WearObjTrigger {

	void onWearObj(Script script, Player player, Integer invIndex, EquipRequest request);

	/**
	 * Return true if you wish to prevent a user from wielding an item
	 */
	boolean blockWearObj(Player player, Integer invIndex, EquipRequest request);
}
