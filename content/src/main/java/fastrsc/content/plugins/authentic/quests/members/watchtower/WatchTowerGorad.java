package fastrsc.content.plugins.authentic.quests.members.watchtower;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.AttackNpcTrigger;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class WatchTowerGorad implements TalkNpcTrigger,
	KillNpcTrigger, AttackNpcTrigger {

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return n.getID() == NpcId.GORAD.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GORAD.id()) {
			player.message("Gorad has gone");
			player.message("He's dropped a tooth, I'll keep that!");
			give(player, ItemId.OGRE_TOOTH.id(), 1);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GORAD.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GORAD.id()) {
			if (player.getCache().hasKey("ogre_grew")) {
				say(script, player, n, "I've come to knock your teeth out!");
				npcsay(script, player, n, "How dare you utter that foul language in my prescence!",
					"You shall die quickly vermin");
				n.startCombat(player);
			} else if (player.getCache().hasKey("ogre_grew_p1") || player.getQuestStage(Quests.WATCHTOWER) > 0) {
				say(script, player, n, "Hello");
				npcsay(script, player, n, "Do you know who you are talking to ?");
				int menu = multi(script, player, n,
					"A big ugly brown creature...",
					"I don't know who you are");
				if (menu == 0) {
					npcsay(script, player, n, "The impudence! take that...");
					player.damage(16);
					say(script, player, n, "Ouch!");
					player.message("The ogre punched you hard in the face!");

				} else if (menu == 1) {
					npcsay(script, player, n, "I am Gorad - who you are dosen't matter",
						"Go now and you may live another day!");
				}
			} else {
				player.message("Gorad is busy, try again later");
			}
		}
	}

	@Override
	public boolean blockAttackNpc(Player player, Npc n) {
		return n.getID() == NpcId.GORAD.id();
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc affectedmob) {
		if (affectedmob.getID() == NpcId.GORAD.id()) {
			npcsay(script, player, affectedmob, "Ho Ho! why would I want to fight a worm ?",
				"Get lost!");
		}
	}
}
