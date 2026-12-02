package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface CatGrowthTrigger {

	/**
	 * Called when a player has accumulated sufficient activity to advance kitten growth
	 */
	public void onCatGrowth(Script script, Player player);

	/**
	 * Called when a player has accumulated sufficient activity to advance kitten growth
	 *
	 * @return
	 */
	boolean blockCatGrowth(Player player);
}
