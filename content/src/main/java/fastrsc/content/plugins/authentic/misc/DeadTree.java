package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.delay;
import fastrsc.content.runtime.Script;

public class DeadTree implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 88;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		player.message("The tree seems to lash out at you!");
		delay(script);
		player.damage((int) (player.getSkills().getLevel(Skill.HITS.id()) * 0.2D));
		player.message("You are badly scratched by the tree");
	}
}
