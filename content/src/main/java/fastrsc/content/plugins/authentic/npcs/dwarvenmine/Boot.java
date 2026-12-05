package fastrsc.content.plugins.authentic.npcs.dwarvenmine;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Boot implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Hello tall person");
		ArrayList<String> options = new ArrayList<>();
		if (player.getQuestStage(Quests.FAMILY_CREST) == 5) {
			options.add("Hello I'm in search of very high quality gold");
		}
		options.add("Hello short person");
		options.add("Why are you called boot?");
		String[] finalOptions = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));

		if (player.getQuestStage(Quests.FAMILY_CREST) == 5) {
			if (option == 0) {
				npcsay(script, player, n, "Hmm well the best gold I know of",
					"is east of the great city of Ardougne",
					"In some certain rocks underground there",
					"Its not the easiest of rocks to get to though I've heard");
				player.updateQuestStage(Quests.FAMILY_CREST, 6);
			}
			else if (option == 2) {
				npcsay(script, player, n, "Because when I was a very young dwarf",
					"I used to sleep in a large boot");
			}
		}
		else {
			if (option == 1) {
				npcsay(script, player, n, "Because when I was a very young dwarf",
					"I used to sleep in a large boot");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BOOT_THE_DWARF.id();
	}

}
