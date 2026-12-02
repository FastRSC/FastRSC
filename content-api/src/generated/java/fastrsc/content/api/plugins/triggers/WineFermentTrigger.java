package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface WineFermentTrigger {

	/**
	 * Called when a player has accumulated sufficient progress for a step in wine fermentation
	 */
	public void onWineFerment(Script script, Player player);

	/**
	 * Called when a player has accumulated sufficient progress for a step in wine fermentation
	 *
	 * @return
	 */
	boolean blockWineFerment(Player player);
}
