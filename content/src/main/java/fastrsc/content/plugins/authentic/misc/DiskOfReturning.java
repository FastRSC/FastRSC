package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.runtime.Script;

import java.util.Optional;

public class DiskOfReturning implements OpInvTrigger {

	public boolean insideMines(Player player) {
		return ((player.getX() >= 250 && player.getX() <= 315) && (player.getY() >= 3325 && player.getY() <= 3400));
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if(item.getCatalogId() == ItemId.DISK_OF_RETURNING.id()) {
			if (player.getLocation().onBlackHole()) {
				player.message("You spin your disk of returning");
				// A noted disk, which the option does not refuse (ItemActionHandler.java:61), is no disk to take, a deliberate deviation (design §2, U182).
				if (!player.getCarriedItems().hasCatalogID(ItemId.DISK_OF_RETURNING.id(), Optional.of(false))) return;
				player.teleport(311, 3348, true);
				var _ = player.getCarriedItems().remove(new Item(ItemId.DISK_OF_RETURNING.id()));
			} else {
				player.message("The disk will only work from in Thordur's black hole");
			}
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.DISK_OF_RETURNING.id();
	}
}
