package fastrsc.content.plugins.shared;

import fastrsc.content.api.constants.Spells;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.SpellPlayerTrigger;
import fastrsc.content.runtime.Script;
import fastrsc.content.runtime.Detached;

public class MagePlayer implements SpellPlayerTrigger {
	@Override
	public void onSpellPlayer(Script script, Player player, Player affectedPlayer, Spells spellEnum) {

	}

	@Override
	public boolean blockSpellPlayer(Player player, Player affectedPlayer, Spells spellEnum) {
		return AttackPlayer.attackPrevented(Detached.NO_SCRIPT, player, affectedPlayer);
	}
}
