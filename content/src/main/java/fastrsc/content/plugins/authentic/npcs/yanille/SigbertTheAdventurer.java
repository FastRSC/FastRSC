package fastrsc.content.plugins.authentic.npcs.yanille;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.minigames.CombatOdyssey;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class SigbertTheAdventurer implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SIGBERT_THE_ADVENTURER.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.SIGBERT_THE_ADVENTURER.id()) {
			if (config(script).WANT_COMBAT_ODYSSEY
				&& CombatOdyssey.getCurrentTier(player) == 7
				&& CombatOdyssey.isTierCompleted(player)) {
				if (CombatOdyssey.biggumMissing(script)) return;
				int newTier = 8;
				CombatOdyssey.assignNewTier(script, player, newTier);
				npcsay(script, player, n, "You're doing the combat odyssey I assume",
					"Well you've made it this far, i guess you have a chance",
					"You now have to kill");
				npcsay(script, player, n, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
				npcsay(script, player, n, "Go see Achetties when you're done");
				return;
			}
			npcsay(script, player, n, "I'd be very careful going up there friend");
			int menu = multi(script, player, n,
				"Why what's up there?",
				"Fear not I am very strong");
			if (menu == 0) {
				npcsay(script, player, n, "Salarin the twisted",
					"One of Kanadarin's most dangerous chaos druids",
					"I tried to take him on and then suddenly felt immensly week",
					"I here he's susceptable to attacks from the mind",
					"However I have no idea what that means",
					"So it's not much help to me");
			} else if (menu == 1) {
				npcsay(script, player, n, "You might find you are not so strong shortly");
			}
		}
	}
}
