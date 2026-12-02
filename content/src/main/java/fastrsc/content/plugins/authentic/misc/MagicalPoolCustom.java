package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MagicalPoolCustom implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return player.getConfig().WANT_OPENPK_POINTS && (obj.getID() == 1166 || obj.getID() == 1155);
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 1155) {
				if (!player.canUsePool()) {
					player.message("You have just died, you must wait for "
						+ player.secondsUntillPool()
						+ " seconds before using this pool again");
					return;
				}
				while (player.getWorld().gameTime()
					- player.getLastMoved() < 10000
					&& player.getLocation().inWilderness()) {
					player.message("You must stand still for 10 seconds before using portal");
					return;
				}
				while (player.getWorld().gameTime()
					- player.getCombatTimer() < 10000
					&& player.getLocation().inWilderness()) {
					player.message("You must be out of combat for 10 seconds before using portal");
					return;
				}
				int option = multi(script, player, "Edgeville", "Varrock", "Lumbridge",
					"Castle (dangerous)", "Graveyard (dangerous)", "Hobgoblins (dangerous)", "Altar (dangerous)",
					"Dragon Maze (dangerous)", "Mage Arena (dangerous)", "Rune rocks (dangerous)", "Dragons (dangerous)", "Seers", "Further underground mage arena");

				if (option == 0) {
					player.teleport(218, 456);
				} else if (option == 1) {
					player.teleport(111, 505);
				} else if (option == 2) {
					player.teleport(120, 648);
				} else if (option == 3) {
					player.teleport(272, 354);
				} else if (option == 4) {
					player.teleport(187, 297);
				} else if (option == 5) {
					player.teleport(218, 271);
				} else if (option == 6) {
					player.teleport(316, 199);
				} else if (option == 7) {
					player.teleport(271, 195);
				} else if (option == 8) {
					player.teleport(224, 110);
				} else if (option == 9) {
					player.teleport(264, 148);
				} else if (option == 10) {
					player.teleport(143, 173);
				} else if (option == 11) {
					player.teleport(505, 456);
				}else if (option == 12) {
					if (player.getConfig().WANT_OPENPK_POINTS || (player.getCache().hasKey("mage_arena") && player.getCache().getInt("mage_arena") >= 2)) {
						teleport(player, 471, 3385);
						player.message("you are teleported further under ground");
					} else {
						mes(script, "you step into the pool");
						delay(script, 2);
						mes(script, "you wet your boots");
						delay(script, 2);
					}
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
