package fastrsc.content.plugins.authentic.npcs.grandtree;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Trainers implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return inArray(n.getID(), NpcId.GNOME_TRAINER_ENTRANCE.id(), NpcId.GNOME_TRAINER_STARTINGNET.id(), NpcId.GNOME_TRAINER_PLATFORM.id(), NpcId.GNOME_TRAINER_ENDINGNET.id());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GNOME_TRAINER_ENTRANCE.id()) {
			say(script, player, n, "hello, what is this place?");
			npcsay(script, player, n, "this my friend, is where we train",
					"it improves our agility, an essential skill");
			say(script, player, n, "looks easy enough");
			npcsay(script, player, n, "if you complete the course...",
					"from the slippery log to the end",
					"your agilty will increase much faster..",
					".. than repeating one obstical");
		} else if (n.getID() == NpcId.GNOME_TRAINER_STARTINGNET.id()) {
			say(script, player, n, "hello");
			npcsay(script, player, n, "this isn't a granny's tea party",
					"let's see some sweat human",
					"go, go ,go ,go");
		} else if (n.getID() == NpcId.GNOME_TRAINER_PLATFORM.id()) {
			say(script, player, n, "this is fun");
			npcsay(script, player, n, "this is training soldier",
					"if you want fun, go make some cocktails");
		} else if (n.getID() == NpcId.GNOME_TRAINER_ENDINGNET.id()) {
			say(script, player, n, "hello");
			npcsay(script, player, n, "hi");
			say(script, player, n, "how are you?");
			npcsay(script, player, n, "im amazed by how much you humans chat",
					"the sign say's training area...",
					"..not pointless conversation area",
					"now move it soldier");
		}
	}

}
