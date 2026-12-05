package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface UseObjTrigger {
	void onUseObj(Script script, Player player, GroundItem item, Item myItem);
	boolean blockUseObj(Player player, GroundItem item, Item myItem);
}
