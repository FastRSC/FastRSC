package fastrsc.content.plugins.authentic.npcs.barbarian;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class Oracle implements
	TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		ArrayList<String> options = new ArrayList<>();
		if (player.getQuestStage(Quests.DRAGON_SLAYER) == 2) {
			options.add("I seek a piece of the map of the isle of Crondor");
		}
		else {
			// We do not proceed with conversation menu.
			say(script, player, n, "Can you impart your wise knowledge to me oh oracle?");
			randomResponse(script, player, n);
			return;
		}

		options.add("Can you impart your wise knowledge to me oh oracle");

		String[] finalOptions = new String[options.size()];
		int option = multi(script, player, n, false, //do not send over
			options.toArray(finalOptions));

		if (option == 0) {
			if (player.getQuestStage(Quests.DRAGON_SLAYER) == 2) {
				say(script, player, n, "I seek a piece of the map of the isle of Crandor");
				npcsay(script, player, n, "The map's behind a door below",
					"But entering is rather tough",
					"And this is what you need to know",
					"You must hold the following stuff",
					"First a drink used by the mage",
					"Next some worm string, changed to sheet",
					"Then a small crustacean cage",
					"Last a bowl that's not seen heat");
			}
			else {
				say(script, player, n, "Can you impart your wise knowledge to me oh oracle?");
				randomResponse(script, player, n);
			}
		}

		else if (option == 1) {
			if (player.getQuestStage(Quests.DRAGON_SLAYER) == 2) {
				say(script, player, n, "Can you impart your wise knowledge to me oh oracle?");
				npcsay(script, player, n, "You must search from within to find your true destiny");
			}
		}
	}

	private void randomResponse(Script script, Player player, Npc n) {
		int rand = DataConversions.random(script, 0, 7);
		switch (rand) {
			case 0:
				npcsay(script, player, n, "You must search from within to find your true destiny");
				break;
			case 1:
				npcsay(script, player, n, "No crisps at the party");
				break;
			case 2:
				npcsay(script, player, n, "It is cunning, almost foxlike");
				break;
			case 3:
				npcsay(script, player, n, "Is it waking up time, I'm not quite sure");
				break;
			case 4:
				npcsay(script, player, n, "When in Asgarnia do as the Asgarnians do");
				break;
			case 5:
				npcsay(script, player, n, "The light at the end of the tunnel is the demon infested lava pit");
				break;
			case 6:
				npcsay(script, player, n, "Watch out for cabbages they are green and leafy");
				break;
			case 7:
				npcsay(script, player, n, "Too many cooks spoil the anchovie pizza");
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.ORACLE.id();
	}
}
