package fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassWell implements OpLocTrigger {

	public static final int WELL = 814;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == WELL;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == WELL) {
			mes(script, "you climb into the well");
			delay(script, 3);
			if ((player.getCache().hasKey("orb_of_light1") && player.getCache().hasKey("orb_of_light2") && player.getCache().hasKey("orb_of_light3") && player.getCache().hasKey("orb_of_light4")) ||
					atQuestStages(player, Quests.UNDERGROUND_PASS, 7, 8, -1)) {
				mes(script, "you feel the grip of icy hands all around you...");
				delay(script, 3);
				player.teleport(722, 3461);
				delay(script);
				displayTeleportBubble(player, player.getX(), player.getY(), true);
				player.message("..slowly dragging you futher down into the caverns");
			} else {
				player.damage((int) (getCurrentLevel(player, Skill.HITS.id()) * 0.2D));
				displayTeleportBubble(player, obj.getX(), obj.getY(), false);
				mes(script, "from below an icy blast of air chills you to your bones");
				delay(script, 3);
				mes(script, "a mystical force seems to blast you back out of the well");
				delay(script, 3);
				player.message("there must be a positive force near by!");
			}
		}
	}
}
