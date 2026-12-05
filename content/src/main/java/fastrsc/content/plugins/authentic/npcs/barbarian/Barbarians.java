package fastrsc.content.plugins.authentic.npcs.barbarian;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Barbarians implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARBARIAN.id() || n.getID() == NpcId.GUNTHOR_THE_BRAVE.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		say(script, player, n, "Hello");
		int randomDiag = DataConversions.random(script, 0, 11);
		if (randomDiag == 0) {
			npcsay(script, player, n, "Go away",
				"This is our village");
		} else if (randomDiag == 1) {
			npcsay(script, player, n, "Hello");
		} else if (randomDiag == 2) {
			npcsay(script, player, n, "Wanna fight?");
			n.startCombat(player);
		} else if (randomDiag == 3) {
			npcsay(script, player, n, "Who are you?");
			say(script, player, n, "I'm a bold adventurer");
			npcsay(script, player, n, "You don't look very strong");
		} else if (randomDiag == 4) {
			player.message("The barbarian grunts");
		} else if (randomDiag == 5) {
			npcsay(script, player, n, "Good day, my dear fellow");
		} else if (randomDiag == 6) {
			npcsay(script, player, n, "ug");
		} else if (randomDiag == 7) {
			npcsay(script, player, n, "I'm a little busy right now",
				"We're getting ready for our next barbarian raid");
		} else if (randomDiag == 8) {
			npcsay(script, player, n, "Beer?");
		} else if (randomDiag == 9) {
			player.message("The barbarian ignores you");
		} else if (randomDiag == 10) {
			npcsay(script, player, n, "Grr");
		} else if (randomDiag == 11) {
			npcsay(script, player, n, "Bones?");
			player.message("The barbarian gives you some bones");
			give(player, ItemId.BONES.id(), 1);
			say(script, player, n, "Err, thanks");
		}
	}
}
