package fastrsc.content.plugins.shared;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.PlayerDeathTrigger;
import fastrsc.content.runtime.Script;

public class PlayerDeath implements PlayerDeathTrigger {
	@Override
	public void onPlayerDeath(Script script, Player player) {
		// nothing to do
	}

	@Override
	public boolean blockPlayerDeath(Player player) {
		return false;
	}
}
