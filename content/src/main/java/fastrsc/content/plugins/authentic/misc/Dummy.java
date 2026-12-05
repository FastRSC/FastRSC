package fastrsc.content.plugins.authentic.misc;

import com.google.inject.spi.Message;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.delay;
import static fastrsc.content.api.plugins.Functions.mes;
import fastrsc.content.runtime.Script;

public class Dummy implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 49 || obj.getID() == 562;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 49) { // Dummy
			mes(script, "You swing at the dummy");
			delay(script, 5);
			player.playerServerMessage(MessageType.QUEST, "You hit the dummy");
			ActionSender.sendSound(player, "combat1");
			if (player.getSkills().getLevel(Skill.ATTACK.id()) <= 7) {
				// this situation not found in replays
				player.incExp(Skill.ATTACK.id(), 20, true);
			} else {
				player.playerServerMessage(MessageType.QUEST, "There is nothing more you can learn from hitting a dummy");
			}
		} else if (obj.getID() == 562) { // fight Dummy
			boolean grantXP = false;
			if (player.getCache().hasKey("combat_dummy")) {
				if (player.getCache().getInt("combat_dummy") < 10) {
					player.getCache().set("combat_dummy", player.getCache().getInt("combat_dummy") + 1);
					grantXP = true;
				}
			} else {
				player.getCache().set("combat_dummy", 1);
				grantXP = true;
			}

			if (grantXP) {
				player.incExp(Skill.ATTACK.id(), 200, true);
			}
			mes(script, "You swing at the dummy");
			delay(script, 5);
			player.playerServerMessage(MessageType.QUEST, "You hit the dummy");
			ActionSender.sendSound(player, "combat1");
			if (!grantXP) {
				// this situation not found in replays
				player.playerServerMessage(MessageType.QUEST, "There is nothing more you can learn from hitting this dummy");
			}
		}
	}
}
