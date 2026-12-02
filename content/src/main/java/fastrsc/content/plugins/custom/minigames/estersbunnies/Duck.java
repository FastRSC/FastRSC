package fastrsc.content.plugins.custom.minigames.estersbunnies;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class Duck implements TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (blockTalkNpc(player, npc)) {
			nodefault(script);

			final int stage = player.getCache().getInt("esters_bunnies");

			npcsay(script, "Hello, my friend");
			npcsay(script, "How can I be of assistance?");

			ArrayList<String> options = new ArrayList<String>();
			options.add("Please impart me your wisdom");

			if (Functions.config(script).ESTERS_BUNNIES_EVENT) {
				if (stage == 5) {
					options.add("I need one of your eggs");
					options.add("Prithee bestow upon me one of thine eggs");
				} else if (stage == 6 && !ifheld(script, ItemId.EASTER_EGG.id(), 1)) {
					options.add("I need another one of your eggs");
					options.add("Prithee bestow upon me another of thine eggs");
				}
			}

			int option = multi(script, options.toArray(new String[0]));
			// Avoid packet manipulation
			if (!Functions.config(script).ESTERS_BUNNIES_EVENT && option > 0) {
				option = 0;
			}

			if (option == 0) {
				final int wisdom = DataConversions.random(script, 0, 9);
				switch (wisdom) {
					case 0:
						npcsay(script, "The unexamined life is not worth living");
						break;
					case 1:
						npcsay(script, "I think therefore I am");
						break;
					case 2:
						npcsay(script, "What is rational is actual and what is actual is rational");
						break;
					case 3:
						npcsay(script, "One cannot step twice in the same river");
						break;
					case 4:
						npcsay(script, "To be is to be perceived");
						break;
					case 5:
						npcsay(script, "Liberty consists in doing what one desires");
						break;
					case 6:
						npcsay(script, "Even while they teach, men learn");
						break;
					case 7:
						npcsay(script, "There is only one good, knowledge, and one evil, ignorance");
						break;
					case 8:
						npcsay(script, "Leisure is the mother of philosophy");
						break;
					case 9:
						npcsay(script, "We are what we repeatedly do. Excellence, then, is not an act, but a habit");
						break;
				}
				say(script, "intersting, thank you");
			} else if (option == 1) {
				npcsay(script, "I am disinclined to acquiesce to your request",
					"Prithee return when you have mastered your tongue");
			} else if (option == 2) {
				if (stage == 6 && player.getConfig().ESTERS_BUNNIES_STINGY_DUCK) {
					npcsay(script, "You are well-spoken",
						"Alas I must not acquiesce to your request",
						"It would be inappropriate in these circumstances");
					return;
				}
				npcsay(script, "You are well-spoken",
					"I am inclined to acquiesce to your request");
				mes(script, "The duck gets a funny look on his face");
				delay(script, 3);
				say(script, "Are you okay?");
				mes(script, "The duck holds up a wing to silence you");
				delay(script, 3);
				mes(script, "With a pop, the duck is now sitting on a magic-looking egg");
				setcoord(script, npc.getLocation());
				addobject(script, ItemId.EASTER_EGG.id(), 1, 200);
				player.getCache().set("esters_bunnies", 6);
				npcsay(script, "There you are",
					"Try not to eat it on your way back");
				if (player.getConfig().ESTERS_BUNNIES_STINGY_DUCK) {
					npcsay(script, "You mustn't lose it",
						"For such an egg, it is only proper to be laid once a year");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.DUCK.id()
			&& player.getCache().hasKey("esters_bunnies")
			&& (player.getCache().getInt("esters_bunnies") > 4
			|| player.getCache().getInt("esters_bunnies") == -1);
	}
}
