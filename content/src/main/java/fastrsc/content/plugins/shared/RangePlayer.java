package fastrsc.content.plugins.shared;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.PlayerRangePlayerTrigger;
import fastrsc.content.runtime.Script;
import fastrsc.content.runtime.Detached;

public class RangePlayer implements PlayerRangePlayerTrigger {
	@Override
	public void onPlayerRangePlayer(Script script, Player player, Player affectedMob) {
	}

	@Override
	public boolean blockPlayerRangePlayer(Player player, Player affectedMob) {
		return AttackPlayer.attackPrevented(Detached.NO_SCRIPT, player, affectedMob);
	}
}
