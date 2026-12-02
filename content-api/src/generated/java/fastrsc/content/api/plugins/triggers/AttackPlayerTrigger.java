package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface AttackPlayerTrigger {
	void onAttackPlayer(Script script, Player player, Player affectedmob);
	/**
	 * Return true if you wish to prevent a user from attacking a mob
	 */
	boolean blockAttackPlayer(Player player, Player affectedmob);
}
