package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.quests.free.PeelingTheOnion;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.runtime.Script;


public class Kresh implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		PeelingTheOnion.kreshDialogue(script, player, n);
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.KRESH.id();
	}
}
