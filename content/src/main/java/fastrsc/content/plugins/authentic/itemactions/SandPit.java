package fastrsc.content.plugins.authentic.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SandPit implements UseLocTrigger {

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == 302 && item.getCatalogId() == ItemId.BUCKET.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, final Item item) {
		if (item.getCatalogId() != ItemId.BUCKET.id()) {
			player.message("Nothing interesting happens");
			return;
		}

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = player.getCarriedItems().getInventory().countId(item.getCatalogId(), Optional.of(false));
		}

		startbatch(script, repeat);
		batchSand(script, player, item);
	}

	private void batchSand(Script script, Player player, Item item) {
		item = player.getCarriedItems().getInventory().get(
			player.getCarriedItems().getInventory().getLastIndexById(item.getCatalogId(), Optional.of(false))
		);
		thinkbubble(script, item);
		player.message("you fill the bucket with sand");
		var _ = player.getCarriedItems().remove(item);
		var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.SAND.id()));
		delay(script);

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchSand(script, player, item);
		}
	}
}
