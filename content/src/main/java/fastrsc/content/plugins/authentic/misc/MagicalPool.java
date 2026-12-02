package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MagicalPool implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return !player.getConfig().WANT_OPENPK_POINTS && (obj.getID() == 1166 || obj.getID() == 1155);
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 1155) {
			if (player.getCache().hasKey("mage_arena") && player.getCache().getInt("mage_arena") >= 2) {
				teleport(player, 471, 3385);
				player.message("you are teleported further under ground");
			} else {
				mes(script, "you step into the pool");
				delay(script, 2);
				mes(script, "you wet your boots");
				delay(script, 2);
			}
		}
		if (obj.getID() == 1166) {
			mes(script, "you step into the sparkling water");
			delay(script, 2);
			mes(script, "you feel energy rush through your veins");
			delay(script, 2);
			teleport(player, 447, 3373);
			player.message("you are teleported to kolodions cave");
		}
	}
}
