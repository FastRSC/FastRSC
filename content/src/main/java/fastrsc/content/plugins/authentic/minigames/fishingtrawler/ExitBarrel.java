package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ExitBarrel implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 1070;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		mes(script, "you climb onto the floating barrel");
		delay(script, 3);
		mes(script, "and begin to kick your way to the shore");
		delay(script, 3);
		mes(script, "you make it to the shore tired and weary");
		delay(script, 3);
		player.teleport(550, 711);
		player.damage(3);
	}

}
