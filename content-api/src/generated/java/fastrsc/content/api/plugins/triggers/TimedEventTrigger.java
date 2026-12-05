package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface TimedEventTrigger {
	void onTimedEvent(Script script, Player player);
	boolean blockTimedEvent(Player player);
}
