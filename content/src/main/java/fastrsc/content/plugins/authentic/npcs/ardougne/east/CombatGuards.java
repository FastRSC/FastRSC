package fastrsc.content.plugins.authentic.npcs.ardougne.east;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class CombatGuards implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return inArray(n.getID(), NpcId.GUARD_TRAINING_CAMP_OGRE.id(), NpcId.GUARD_TRAINING_CAMP_DUMMY.id());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GUARD_TRAINING_CAMP_DUMMY.id()) {
			say(script, player, n, "hello");
			npcsay(script, player, n, "hello soldier");
			say(script, player, n, "i'm more of an adventurer really");
			npcsay(script, player, n, "in this day and age we're all soldiers",
				"no time to waste gassing - fight, fight, fight");
		} else if (n.getID() == NpcId.GUARD_TRAINING_CAMP_OGRE.id()) {
			say(script, player, n, "hello");
			npcsay(script, player, n, "well hello brave warrior",
				"these ogres have been terrorising the area",
				"they've eaten four children last week alone");
			say(script, player, n, "brutes");
			npcsay(script, player, n, "so we decided to use them for target practice",
				"a fair punishment");
			say(script, player, n, "indeed");
		}
	}
}
