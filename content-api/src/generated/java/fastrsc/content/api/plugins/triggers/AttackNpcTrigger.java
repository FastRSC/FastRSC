package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface AttackNpcTrigger {
	void onAttackNpc(Script script, Player player, Npc affectedmob);
	boolean blockAttackNpc(Player player, Npc affectedmob);
}
