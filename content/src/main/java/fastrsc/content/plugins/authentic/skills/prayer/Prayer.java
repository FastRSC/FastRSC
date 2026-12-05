package fastrsc.content.plugins.authentic.skills.prayer;

import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Prayer implements OpLocTrigger {

	@Override
	public void onOpLoc(Script script, Player player, final GameObject object, String command) {
		boolean wantsRecharge = command.equalsIgnoreCase("recharge at");
		boolean allowRecharge = !player.getConfig().LACKS_PRAYERS;
		if (wantsRecharge && !allowRecharge) {
			player.message("World does not feature prayers!");
		} else if (wantsRecharge && allowRecharge) {
			int maxPray = getMaxLevel(player, Skill.PRAYER.id()) + (object.getID() == 200 ? 2 : 0);
			if (getCurrentLevel(player, Skill.PRAYER.id()) == maxPray) {
				player.playerServerMessage(MessageType.QUEST, "You already have full prayer points");
				// Upstream sets the prayer points to the level's here (Prayer.java:23); the drain's count is kept, a
				// deliberate deviation (design §2, U200).
			} else {
				player.playerServerMessage(MessageType.QUEST, "You recharge your prayer points");
				player.playSound("recharge");
				boolean sendUpdate = player.getClientLimitations().supportsSkillUpdate;
				if (getCurrentLevel(player, Skill.PRAYER.id()) < maxPray) {
					player.getSkills().setLevel(Skill.PRAYER.id(), maxPray, sendUpdate);
					if (!sendUpdate) {
						player.getSkills().sendUpdateAll();
					}
				}
			}
		}
		// chaos altar in Yanille dungeon is a trapdoor
		if (wantsRecharge && (object.getID() == 625 && object.getY() == 3573)) {
			delay(script);
			mes(script, "Suddenly a trapdoor opens beneath you");
			delay(script, 3);
			player.teleport(608, 3525);
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return command.equals("recharge at");
	}

}
