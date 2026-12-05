package fastrsc.content.plugins.authentic.npcs.yanille;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class ColonelRadick implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.COLONEL_RADICK.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.COLONEL_RADICK.id()) {
			npcsay(script, player, n, "Who goes there?",
				"friend or foe?");
			int menu = multi(script, player, n, false, //do not send over
				"Friend",
				"foe",
				"Why's this town so heavily defended?");
			if (menu == 0) {
				say(script, player, n, "Friend");
				npcsay(script, player, n, "Ok good to hear it");
			} else if (menu == 1) {
				say(script, player, n, "Foe");
				npcsay(script, player, n, "Oh righty");
				n.startCombat(player);
			} else if (menu == 2) {
				say(script, player, n, "Why's this town so heavily defended?");
				npcsay(script, player, n, "Yanille is on the southwest border of Kandarin",
					"Beyond here you go into the feldip hills",
					"Which is major ogre teritory",
					"Our job is to defend Yanille from the ogres");
			}
		}
	}
}
