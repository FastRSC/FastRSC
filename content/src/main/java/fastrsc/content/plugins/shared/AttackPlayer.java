package fastrsc.content.plugins.shared;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class AttackPlayer {
	public static boolean attackPrevented(Script script, Player player, Player affectedMob) {
		boolean prevented = false;
		if (player.getConfig().USES_PK_MODE) {
			if (affectedMob.getLocation().isInBank(player.getConfig().BASED_MAP_DATA)) {
				player.message("You cannot attack other players inside the bank");
				prevented = true;
			}

			Npc guard = ifnearvisnpc_(player, NpcId.GUARD.id(), 3);
			if (guard != null) {
				guard.getUpdateFlags().setChatMessage(new ChatMessage(guard, "Hey! No fighting!", player));
				delay(script, 2);
				guard.startCombat(player);
				prevented = true;
			}
		}
		return prevented;
	}

	// don't ask
	private static Npc ifnearvisnpc_(Player player, int npcId, int radius) {
		final Iterable<Npc> npcsInView = player.getViewArea().getNpcsInView();
		Npc closestNpc = null;
		for (int next = 0; next < radius; next++) {
			for (final Npc n : npcsInView) {
				if (n.getID() == npcId && n.withinRange(player.getLocation(), next) && !n.isBusy()) {
					closestNpc = n;
				}
			}
		}
		return closestNpc;
	}
}
