package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class InspectNet implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 1102 || obj.getID() == 1101;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		mes(script, "you inspect the net");
		delay(script, 3);
		FishingTrawler trawler = player.getWorld().getFishingTrawler(player);

		if (trawler != null && trawler.isNetBroken()) {
			player.message("it's begining to rip");
			if (!player.getCarriedItems().hasCatalogID(ItemId.ROPE.id(), Optional.of(false))) {
				player.message("you'll need some rope to fix it");
				return;
			}
			mes(script, "you attempt to fix it with your rope");
			delay(script, 3);
			if (DataConversions.random(script, 0, 1) == 0) {
				// The rope may be gone by the end of the attempt, a deliberate deviation (design §2, U182).
				if (!player.getCarriedItems().hasCatalogID(ItemId.ROPE.id(), Optional.of(false))) return;
				player.message("you manage to fix the net");
				var _ = player.getCarriedItems().remove(new Item(ItemId.ROPE.id()));
				trawler.setNetBroken(false);
			} else {
				player.message("but you fail in the harsh conditions");
			}
		} else {
			player.message("it is not damaged");
		}
	}

}
