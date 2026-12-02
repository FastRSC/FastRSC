package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MagicGuildPortals implements OpBoundTrigger {

	private static int[] MAGIC_PORTALS = {147, 148, 149};

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return inArray(obj.getID(), MAGIC_PORTALS);
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (inArray(obj.getID(), MAGIC_PORTALS)) {
			player.playerServerMessage(MessageType.QUEST, "you enter the magic portal");
			if (obj.getID() == MAGIC_PORTALS[0]) {
				player.teleport(212, 695);
			} else if (obj.getID() == MAGIC_PORTALS[1]) {
				player.teleport(511, 1452);
			} else if (obj.getID() == MAGIC_PORTALS[2]) {
				player.teleport(362, 1515);
			}
			delay(script);
			displayTeleportBubble(player, player.getX(), player.getY(), false);
		}
	}
}
