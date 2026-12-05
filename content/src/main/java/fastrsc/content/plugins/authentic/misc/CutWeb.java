package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.UseBoundTrigger;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.util.rsc.Formulae;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class CutWeb implements UseBoundTrigger,
	OpBoundTrigger {

	private static int WEB = 24;

	@Override
	public boolean blockUseBound(Player player, GameObject obj, Item item) {
		return obj.getID() == WEB;
	}

	@Override
	public void onUseBound(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == WEB) {
			ItemDefinition def = item.getDef(player.getWorld());
			String name = def.getName().toLowerCase();
			if (name.contains("staff") || name.contains("bow") || name.contains("cythe") ||
					(def.getWieldPosition() != 4 &&
					item.getCatalogId() != ItemId.KNIFE.id())) {
				player.message("Nothing interesting happens");
				return;
			}
			mes(script, "You try to destroy the web...");
			delay(script, 3);
			if (Formulae.cutWeb(script)) {
				player.message("You slice through the web");
				ActionSender.sendSound(player, "combat1");
				changeloc(obj, (int) config(script).scaledGameMs(30000), 16);
			} else {
				player.message("You fail to cut through it");
				delay(script);
			}
		}
	}

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return player.getConfig().WANT_LEFTCLICK_WEBS
			&& obj.getID() == WEB;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		boolean canCut = false;
		//First, check their equipment for an appropriate weapon
		if (config(script).WANT_EQUIPMENT_TAB) {
			Item weapon = player.getCarriedItems().getEquipment().get(4);
			if (weapon != null)
				canCut = true;
		}

		if (!canCut) {
			//Next check their inventory for an appropriate weapon
			Item inventoryItem = null;
			for (int i = 0; i < player.getCarriedItems().getInventory().size(); i++) {
				inventoryItem = player.getCarriedItems().getInventory().get(i);
				if (inventoryItem != null && inventoryItem.getDef(player.getWorld()).getWieldPosition() == 4)
					canCut = true;
			}

			if (!canCut) {
				//Lastly, check if they have a knife
				if (player.getCarriedItems().hasCatalogID(ItemId.KNIFE.id())) {
					canCut = true;
				}
			}
		}

		if (canCut) {
			mes(script, "You try to destroy the web...");
			delay(script, 3);
			if (Formulae.cutWeb(script)) {
				player.message("You slice through the web");
				delay(script);
				delloc(obj);
				addloc(obj.getWorld(), obj.getLoc(), 30000);
			} else {
				player.message("You fail to cut through it");
				delay(script);
			}
		} else {
			player.message("Nothing interesting happens");
			delay(script);
		}
	}
}
