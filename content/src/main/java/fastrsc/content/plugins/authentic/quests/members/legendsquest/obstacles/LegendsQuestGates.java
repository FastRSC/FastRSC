package fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestGates implements OpLocTrigger {

	public static final int LEGENDS_HALL_DOOR = 1080;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == LEGENDS_HALL_DOOR;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == LEGENDS_HALL_DOOR) {
			if (command.equalsIgnoreCase("open")) {
				if (player.getQuestStage(Quests.LEGENDS_QUEST) >= 11 || player.getQuestStage(Quests.LEGENDS_QUEST) == -1) {
					doDoor(obj, player, 497);
					player.message("You open the impressive wooden doors.");
					if (player.getY() <= 539) {
						player.teleport(513, 541);
					} else {
						player.teleport(513, 539);
					}
				} else {
					mes(script, "You need to complete the Legends Guild Quest");
					delay(script, 2);
					mes(script, "before you can enter the Legends Guild");
					delay(script, 2);
				}
			} else if (command.equalsIgnoreCase("search")) {
				player.message("Nothing interesting happens");
			}
		}
	}
}
