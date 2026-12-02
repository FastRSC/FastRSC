package fastrsc.content.plugins.authentic.quests.members.digsite;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class DigsiteGuide implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.DIGSITE_GUIDE.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.DIGSITE_GUIDE.id()) {
			say(script, player, n, "Hello, who are you ?");
			npcsay(script, player, n, "Hello, I am the panning guide",
				"I'm here to teach you how to pan for gold");
			say(script, player, n, "Excellent!");
			npcsay(script, player, n, "Let me explain how panning works...",
				"First You need a panning tray",
				"Use the tray in the panning points in the water",
				"Then examine your tray",
				"If you find any gold, take it to the expert",
				"Up in the museum storage facility",
				"He will calculate it's value for you");
			say(script, player, n, "Okay thanks");
		}
	}
}
