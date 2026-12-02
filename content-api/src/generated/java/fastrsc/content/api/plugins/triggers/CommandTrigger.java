package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface CommandTrigger {
	void onCommand(Script script, Player player, String cmd, String[] args);
	boolean blockCommand(Player player, String cmd, String[] args);
}
