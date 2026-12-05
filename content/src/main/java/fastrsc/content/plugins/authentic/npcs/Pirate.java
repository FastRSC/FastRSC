package fastrsc.content.plugins.authentic.npcs;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Pirate implements TalkNpcTrigger {
	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return inArray(n.getID(),
			NpcId.PIRATE_LVL27.id(), NpcId.PIRATE_LVL30.id());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		int mood = DataConversions.getRandom(script).nextInt(25);

		say(script, player, n, "Hello");

		if (mood == 0)
			npcsay(script, player, n, "shiver me timbers");
		else if (mood == 1)
			npcsay(script, player, n, "I'm the scourge of the seven seas");
		else if (mood == 2)
			npcsay(script, player, n, "Arrrh ye lily livered landlubber");
		else if (mood == 3)
			npcsay(script, player, n, "Ahoy there");
		else if (mood == 4)
			npcsay(script, player, n, "Avast me hearties");
		else if (mood == 5)
			npcsay(script, player, n, "Arrh, I be in search of buried treasure");
		else if (mood == 6)
			npcsay(script, player, n, "Arrh be off with ye");
		else if (mood == 7)
			npcsay(script, player, n, "A pox on ye");
		else if (mood == 8)
			npcsay(script, player, n, "Keel haul them I say");
		else if (mood == 9)
			npcsay(script, player, n, "Yo ho ho me hearties");
		else if (mood == 10)
			npcsay(script, player, n, "Splice the mainbrace");
		else if (mood == 11)
			npcsay(script, player, n, "Avast behind");
		else if (mood == 12)
			npcsay(script, player, n, "Arrh ye scury sea dog");
		else if (mood == 13)
			npcsay(script, player, n, "3 days at port for resupply then out on the high sea");
		else if (mood == 14)
			npcsay(script, player, n, "Yo ho ho and bottle of alchopop");
		else if (mood == 15)
			npcsay(script, player, n, "Batton down the hatches there's a storm a brewin");
		else if (mood == 16) {
			npcsay(script, player, n, "I think ye'll be taking a long walk off a short plank");
			n.startCombat(player);
		}
		else if (mood == 17)
			npcsay(script, player, n, "Arrh");
		else if (mood == 18)
			npcsay(script, player, n, "Good day to you my dear sir");
		else if (mood == 19)
			npcsay(script, player, n, "Yo ho ho and a bottle of a rum");
		else if (mood == 20)
			npcsay(script, player, n, "Great blackbeard's beard");
		else if (mood == 21)
			npcsay(script, player, n, "Arrh I'll keel haul ye");
		else if (mood == 22)
			npcsay(script, player, n, "Arrh arrh");
		else if (mood == 23)
			npcsay(script, player, n, "Man overboard");
		else if (mood == 24) {
			npcsay(script, player, n, "avast behind");
			say(script, player, n, "I'm not that fat");
		}
	}
}
