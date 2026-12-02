package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class CoalTrucks implements OpLocTrigger, UseLocTrigger {

	private static int COAL_TRUCK = 383;

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == COAL_TRUCK) {
			if (player.getCache().hasKey("coal_truck") && player.getCache().getInt("coal_truck") > 0) {
				int coalLeft = player.getCache().getInt("coal_truck");
				player.playerServerMessage(MessageType.QUEST, "You remove a piece of coal from the truck");
				give(player, ItemId.COAL.id(), 1);
				player.getCache().set("coal_truck", coalLeft - 1);
			} else {
				player.playerServerMessage(MessageType.QUEST, "there is no coal left in the truck\"");
			}
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == COAL_TRUCK;
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == COAL_TRUCK && item.getCatalogId() == ItemId.COAL.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == COAL_TRUCK && item.getCatalogId() == ItemId.COAL.id()) {
			int coalAmount = player.getCarriedItems().getInventory().countId(ItemId.COAL.id());
			for (int i = 0; i < coalAmount; i++) {
				// The coal may be gone after a pass's wait, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.COAL.id(), 1)) return;
				if (player.getCache().hasKey("coal_truck")) {
					if (player.getCache().getInt("coal_truck") >= 120) {
						player.message("The coal truck is full");
						break;
					}
					int coalDeposited = player.getCache().getInt("coal_truck");
					player.getCache().set("coal_truck", coalDeposited + 1);
				} else {
					player.getCache().set("coal_truck", 1);
				}
				player.playerServerMessage(MessageType.QUEST, "You put a piece of coal in the truck");
				var _ = player.getCarriedItems().remove(new Item(ItemId.COAL.id()));
				delay(script);
			}
		}
	}
}
