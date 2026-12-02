package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.constants.Spells;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface SpellPlayerTrigger {
	/**
	 * Called when you mage a Player
	 */
	void onSpellPlayer(Script script, Player player, Player affectedPlayer, Spells spellEnum);
	/**
	 * Return true if you wish to prevent the cast
	 *
	 * @return
	 */
	boolean blockSpellPlayer(Player player, Player affectedPlayer, Spells spellEnum);
}
