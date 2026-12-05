package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class BailingBucket implements OpInvTrigger {

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		/*if (player.isBusy()) {
			return;
		}*/

		FishingTrawler trawler = player.getWorld().getFishingTrawler(player);
		if (trawler != null && (trawler.getShipAreaWater().inBounds(player.getLocation())
			|| trawler.getShipArea().inBounds(player.getLocation()))) {
			// 1st stage boat
			if(player.getY() >= 741 && player.getY() <= 743) {
				player.message("you bail a little water...");
			}
			else {
				player.message("you begin to bail a bucket load of water");
			}
			delay(script);
			trawler.bailWater();
		} else {
			// player.message("");
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.BAILING_BUCKET.id();
	}

}
