package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.Formulae;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Hopper implements UseLocTrigger, OpLocTrigger {

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return (obj.getID() == 52 || obj.getID() == 173 || obj.getID() == 246 || obj.getID() == 343) && item.getCatalogId() == ItemId.GRAIN.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getAttribute("contains_item", null) != null) {
			player.message("There is already grain in the hopper");
			return;
		}
		thinkbubble(script, item);
		obj.setAttribute("contains_item", item.getCatalogId());
		// The trigger's item is still carried at the plugin's first run (design §2, U178).
		var _ = player.getCarriedItems().remove(item);
		player.message("You put the grain in the hopper");
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getGameObjectDef() != null && obj.getGameObjectDef().getName().toLowerCase().equals("hopper") && command.equals("operate");
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		mes(script, "You operate the hopper");
		delay(script);
		player.playSound("mechanical");
		int contains = obj.getAttribute("contains_item", -1);
		if (contains != ItemId.GRAIN.id()) {
			player.message("Nothing interesting happens");
			return;
		}
		player.message("The grain slides down the chute");

		int offY = 0;
		/* Chute in Chef's guild has offsetY -2 from calculated */
		if (obj.getX() == 179 && obj.getY() == 2371) {
			offY = -2;
		}

		if (obj.getID() == 246) {
			addobject(player.getWorld(), ItemId.FLOUR.id(), 1, 162, 3533);
		} else {
			addobject(player.getWorld(), ItemId.FLOUR.id(), 1, obj.getX(), Formulae.getNewY(Formulae.getNewY(obj.getY(), false), false) + offY);
		}
		obj.removeAttribute("contains_item");
	}

}
