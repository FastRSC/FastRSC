package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class CraftingCape implements OpInvTrigger {

	private boolean canTeleport(Script script, Player player) {
		if (player.getLocation().wildernessLevel() >= 30 || player.getLocation().isInFisherKingRealm()
			|| player.getLocation().isInsideGrandTreeGround()
			|| (player.getLocation().inModRoom() && !player.isAdmin())) {
			mes(script, "A mysterious force blocks your teleport!");
			delay(script, 3);
			mes(script, "You can't use this teleport after level 30 wilderness");
			delay(script, 3);
			return false;
		}
		if (player.getCarriedItems().getInventory().countId(ItemId.ANA_IN_A_BARREL.id()) > 0) {
			mes(script, "You can't teleport while holding Ana,");
			delay(script, 3);
			mes(script, "It's just too difficult to concentrate.");
			delay(script, 3);
			return false;
		}
		return true;
	}

	private void checkPlagueSample(Script script, Player player) {
		if (player.getCarriedItems().hasCatalogID(ItemId.PLAGUE_SAMPLE.id())) {
			mes(script, "the plague sample is too delicate...");
			delay(script, 3);
			mes(script, "it disintegrates in the crossing");
			delay(script, 3);
			while (player.getCarriedItems().getInventory().countId(ItemId.PLAGUE_SAMPLE.id()) > 0) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.PLAGUE_SAMPLE.id()));
			}
		}
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (command.equalsIgnoreCase("Teleport") && canTeleport(script, player)) {
			mes(script, "With a swish of your cape");
			delay(script, 3);
			checkPlagueSample(script, player);
			if (item.getCatalogId() == ItemId.CRAFTING_CAPE.id()) {
				player.teleport(347, 599, true);
				mes(script, "You teleport to the Crafting Guild");
				delay(script, 3);
			}
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return (item.getCatalogId() == ItemId.CRAFTING_CAPE.id()
			&& command.equalsIgnoreCase("Teleport"));
	}
}
