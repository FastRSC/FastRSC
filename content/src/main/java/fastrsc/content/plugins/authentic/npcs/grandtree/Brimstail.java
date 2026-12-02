package fastrsc.content.plugins.authentic.npcs.grandtree;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Brimstail implements TalkNpcTrigger, OpLocTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BRIMSTAIL.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		say(script, player, "Hello");
		delay(script, 3);
		player.message("The gnome is chanting");
		delay(script, 3);
		player.message("he does not respond");
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 667;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		player.message("you enter the cave");
		delay(script, 3);
		player.message("it leads to a ladder");
		delay(script, 3);
		player.message("you climb down");
		player.teleport(730, 3334, false);
	}
}
