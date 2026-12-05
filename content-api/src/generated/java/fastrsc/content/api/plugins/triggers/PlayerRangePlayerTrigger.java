package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface PlayerRangePlayerTrigger {
	/**
	 * Called when a player ranges another player
	 */
	void onPlayerRangePlayer(Script script, Player player, Player affectedMob);
	/**
	 * Return true if you wish to prevent a user from ranging a player
	 */
	boolean blockPlayerRangePlayer(Player player, Player affectedMob);
}
