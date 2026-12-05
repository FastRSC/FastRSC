package fastrsc.content.plugins.shared;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.PlayerLoginTrigger;
import fastrsc.content.runtime.Script;

public class PlayerLogin implements PlayerLoginTrigger {
	@Override
	public void onPlayerLogin(Script script, Player player) {
		// nothing to do
	}

	@Override
	public boolean blockPlayerLogin(Player player) {
		return false;
	}
}
