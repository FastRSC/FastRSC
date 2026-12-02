package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;

import static fastrsc.content.api.plugins.Functions.delay;
import static fastrsc.content.api.plugins.Functions.mes;
import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class AgilityCape implements OpInvTrigger {

	private boolean canTeleport(Script script, Player player) {
		if (player.getLocation().wildernessLevel() >= 30 || player.getLocation().isInFisherKingRealm()
			|| player.getLocation().isInsideGrandTreeGround()
			|| (player.getLocation().inModRoom() && !player.isAdmin())) {
			mes(script, "A mysterious force blocks your teleport!");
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

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() != ItemId.AGILITY_CAPE.id()) return;

		if (canTeleport(script, player)) {
			mes(script, "You turn on the spot");
			delay(script, 3);
			if (ifrandom(script, 2)) {
				mes(script, "And trip!");
				player.damage(1);
				say(script, "ouch");
				mes(script, "Aren't you supposed to be good at balancing?");
				return;
			}
			player.teleport(591, 765, true);
			mes(script, "You teleport to the Yanille agility dungeon");
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.AGILITY_CAPE.id();
	}
}
