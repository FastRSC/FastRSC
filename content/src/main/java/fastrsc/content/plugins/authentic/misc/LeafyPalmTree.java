package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LeafyPalmTree implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 1176;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 1176) {
			mes(script, "You give the palm tree a good shake.");
			delay(script, 2);
			mes(script, "A palm leaf falls down.");
			delay(script);
			addobject(ItemId.PALM_TREE_LEAF.id(), 1, obj.getX(), obj.getY(), player);
			changeloc(obj, (int) config(script).scaledGameMs(15000), 33);
		}
	}
}
