package fastrsc.content.plugins.shared;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.PlayerLogoutTrigger;
import fastrsc.content.runtime.Script;

public class PlayerLogout implements PlayerLogoutTrigger {
	@Override
	public void onPlayerLogout(Script script, Player player) {
		// nothing to do
	}

	@Override
	public boolean blockPlayerLogout(Player player) {
		return false;
	}
}
