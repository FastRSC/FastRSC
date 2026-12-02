package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class FillHole implements OpLocTrigger {

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (player.getCarriedItems().remove(new Item(ItemId.SWAMP_PASTE.id())) != -1) {
			delloc(obj);
			player.message("you fill the hole with swamp paste");
		} else {
			player.message("you'll need some swamp paste to fill that");
		}
		delay(script);
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 1077 || obj.getID() == 1071;
	}
}
