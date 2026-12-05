package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface OpBoundTrigger {
	void onOpBound(Script script, Player player, GameObject obj, Integer click);
	boolean blockOpBound(Player player, GameObject obj, Integer click);
}
