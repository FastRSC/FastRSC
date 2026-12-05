package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class PeterSkippin implements TalkNpcTrigger, KillNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() != NpcId.PETER_SKIPPIN.id()) return;

		npcsay(script, "Oh hey",
			"Welcome to RuneScape");
		if (multi(script, "I'd like to skip the tutorial", "Thank you") != 0) return;
		npcsay(script, "Ok");

		if (player.getIronMan() == IronmanMode.Hardcore.id()) {
			npcsay(script, "You look like a pretty hardcore person",
				"I'll let you handle skipping the tutorial on your own",
				"You can either select the option from the Settings menu",
				"Or type \"::skiptutorial\" in your chatbox");
		} else {
			npcattack(script);
			say(script, "What are you doing?!");
			npcsay(script, "Sending you to Lumbridge",
				"Have fun kid");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.PETER_SKIPPIN.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc npc) {
		if (npc.getID() != NpcId.PETER_SKIPPIN.id()) return;

		// Peter Skippin is invincible
		npc.getSkills().setLevel(Skill.HITS.id(), npc.getDef().getHits());
		npc.killed = false;
		npcsay(script, "I'm the most non-competitive",
			"So I win");
		return;
	}

	@Override
	public boolean blockKillNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.PETER_SKIPPIN.id();
	}
}
