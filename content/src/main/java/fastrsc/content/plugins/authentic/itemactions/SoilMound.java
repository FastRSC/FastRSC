package fastrsc.content.plugins.authentic.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SoilMound implements UseLocTrigger {

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == 1276 && item.getCatalogId() == ItemId.BUCKET.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, final Item item) {
		final int itemID = item.getCatalogId();
		final int refilledID = ItemId.SOIL.id();
		if (item.getNoted() || itemID != ItemId.BUCKET.id()) {
			player.message("Nothing interesting happens");
			return;
		}

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = player.getCarriedItems().getInventory().countId(itemID, Optional.of(false));
		}

		startbatch(script, repeat);
		batchFill(script, player, item, refilledID);
	}

	private void batchFill(Script script, Player player, Item bucket, int filledId) {
		bucket = player.getCarriedItems().getInventory().get(
			player.getCarriedItems().getInventory().getLastIndexById(bucket.getCatalogId(), Optional.of(false)));

		if (bucket == null) return;

		thinkbubble(script, bucket);
		player.message("you fill the bucket with soil");
		var _ = player.getCarriedItems().remove(bucket);
		give(player, filledId, 1);

		delay(script);

		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchFill(script, player, bucket, filledId);
		}
	}
}
