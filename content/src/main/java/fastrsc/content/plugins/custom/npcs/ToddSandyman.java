package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.plugins.custom.minigames.ABoneToPick;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class ToddSandyman implements TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		npcsay(script, "Hey, get out of here!",
			"You'll just get yourself hurt");

		ArrayList<String> options = new ArrayList<String>();
		options.add("Alright fine!");
		options.add("Can you make some planks for me?");
		if (Functions.config(script).A_BONE_TO_PICK
			&& ABoneToPick.getStage(player) == ABoneToPick.TALKED_TO_ODDENSTEIN
			&& !ifheld(script, ItemId.WOODEN_BOX.id(), 1)) {
			options.add("Can you help me make a wooden box?");
		}

		int choice = multi(script, options.toArray(new String[0]));
		if (choice == 1) {
			npcsay(script, "I'm not set up yet to just take random orders");
		} else if (choice == 2 && Functions.config(script).A_BONE_TO_PICK) {
			boolean hasPlanks = ifheld(script, ItemId.PLANK.id(), 5);
			boolean hasLogs = ifheld(script, ItemId.LOGS.id(), 5);
			if (hasLogs || hasPlanks) {
				final String word = hasLogs ? "logs" : "planks";
				final int id = hasLogs ? ItemId.LOGS.id() : ItemId.PLANK.id();
				say(script, "I have the " + word + " you asked for");
				mes(script, "Todd takes the " + word + " from you");
				// The logs or planks may be gone by the end of the talk, a deliberate deviation (design §2, U179).
				if (!ifheld(script, id, 5)) return;
				remove(script, id, 5);
				delay(script, 3);
				if (hasLogs) {
					mes(script, "Todd runs the logs through the mill to convert them into planks");
					delay(script, 3);
				}
				mes(script, "Todd arranges the planks and hammers some nails into them");
				delay(script, 3);
				mes(script, "You don't really understand what he's doing");
				delay(script, 3);
				mes(script, "After a minute, Todd hands you a wooden box");
				give(script, ItemId.WOODEN_BOX.id(), 1);
				delay(script, 3);
				npcsay(script, "You really should learn a thing or two about carpentry",
					"Imagine not knowing how to make something as simple as a box");
				return;
			}

			npcsay(script, "A wooden box you say?",
				"If it'll get you out of here sure",
				"Should be pretty simple",
				"Surprised you can't figure it out for yourself",
				"I assume you don't know much about carpentry then",
				"All you'll need is a hammer, some nails, and 5 planks",
				"I've already got some nails and a hammer",
				"If you bring me 5 logs or 5 planks I can make the box for you");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.TODD_SANDYMAN.id();
	}
}
