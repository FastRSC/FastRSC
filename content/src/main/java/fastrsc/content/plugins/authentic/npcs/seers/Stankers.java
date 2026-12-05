package fastrsc.content.plugins.authentic.npcs.seers;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Stankers implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.STANKERS.id()) {
			npcsay(script, player, n, "Hello bold adventurer");
			int menu = multi(script, player, n,
				"Are these your trucks?",
				"Hello Mr Stankers");
			if (menu == 0) {
				npcsay(script, player, n, "Yes, I use them to transport coal over the river",
					"I will let other people use them too",
					"I'm a nice person like that",
					"Just put coal in a truck and I'll move it down to my depot over the river");
			} else if (menu == 1) {
				npcsay(script, player, n, "Would you like a poison chalice?");
				int subMenu = multi(script, player, n, false, //do not send over
					"Yes please",
					"what's a poison chalice?",
					"no thankyou");
				if (subMenu == 0) {
					say(script, player, n, "Yes please");
					player.message("Stankers hands you a glass of strangely coloured liquid");
					give(player, ItemId.POISON_CHALICE.id(), 1);
				} else if (subMenu == 1) {
					say(script, player, n, "What's a poison chalice?");
					npcsay(script, player, n, "It's an exciting drink I've invented",
						"I don't know what it tastes like",
						"I haven't tried it myself");
				} else if (subMenu == 2) {
					say(script, player, n, "No thankyou");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.STANKERS.id();
	}
}
