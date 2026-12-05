package fastrsc.content.api.plugins.triggers;


import fastrsc.content.api.constants.Spells;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface SpellInvTrigger {
	/**
	 * Called when you cast on an item
	 */
	void onSpellInv(Script script, Player player, Integer invIndex, Integer itemID, Spells spellEnum);
	/**
	 * Return true if you wish to prevent the cast
	 *
	 * @return
	 */
	boolean blockSpellInv(Player player, Integer invIndex, Integer itemID, Spells spellEnum);
}
