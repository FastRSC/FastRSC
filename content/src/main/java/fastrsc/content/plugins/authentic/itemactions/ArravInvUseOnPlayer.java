package fastrsc.content.plugins.authentic.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UsePlayerTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ArravInvUseOnPlayer implements UsePlayerTrigger {

	@Override
	public boolean blockUsePlayer(Player player, Player otherPlayer, Item item) {
		if (!player.isIronMan() && !otherPlayer.isIronMan()) {
			return false;
		}
		if (item.getCatalogId() == ItemId.BROKEN_SHIELD_ARRAV_1.id() || item.getCatalogId() == ItemId.BROKEN_SHIELD_ARRAV_2.id()) {
			return true;
		}
		if (item.getCatalogId() == ItemId.PHOENIX_GANG_WEAPON_KEY.id()) {
			return true;
		}
		if (item.getCatalogId() == ItemId.CERTIFICATE.id()) {
			return true;
		}
		if (item.getCatalogId() == ItemId.CANDLESTICK.id()) {
			return true;
		}
		if (item.getCatalogId() == ItemId.MISCELLANEOUS_KEY.id()) {
			return true;
		}
		return false;
	}

	@Override
	public void onUsePlayer(Script script, Player player, Player otherPlayer, Item item) {
		if (item.getCatalogId() == ItemId.MISCELLANEOUS_KEY.id()
			|| item.getCatalogId() == ItemId.CANDLESTICK.id()
			|| item.getCatalogId() == ItemId.CERTIFICATE.id()
			|| item.getCatalogId() == ItemId.BROKEN_SHIELD_ARRAV_1.id()
			|| item.getCatalogId() == ItemId.BROKEN_SHIELD_ARRAV_2.id()
			|| item.getCatalogId() == ItemId.PHOENIX_GANG_WEAPON_KEY.id()) {
			if (otherPlayer.getCarriedItems().getInventory().full()) {
				player.message("Other player doesn't have enough inventory space to receive the object");
				return;
			}
			player.resetPath();
			otherPlayer.resetPath();
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
			give(otherPlayer, item.getCatalogId(), 1);
			mes(script, "You give the " + item.getDef(player.getWorld()).getName() + " to " + otherPlayer.getUsername());
			delay(script);
			otherPlayer.message(player.getUsername() + " has given you a " + item.getDef(player.getWorld()).getName());
		}
	}
}
