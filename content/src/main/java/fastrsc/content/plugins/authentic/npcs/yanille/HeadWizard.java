package fastrsc.content.plugins.authentic.npcs.yanille;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class HeadWizard implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (config(script).WANT_MISSING_GUILD_GREETINGS && n.getID() == NpcId.HEAD_WIZARD.id()) {
			if (getCurrentLevel(player, Skill.MAGIC.id()) < 66) {
				npcsay(script, player, n, "Hello, you need a magic level of 66 to get in here",
						"The magical energy in here is unsafe for those below that level");
			} else {
				npcsay(script, player, n, "Hello welcome to the wizard's guild",
						"Only accomplished wizards are allowed in here",
						"Feel free to use any of our facilities");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return player.getConfig().WANT_MISSING_GUILD_GREETINGS && n.getID() == NpcId.HEAD_WIZARD.id();
	}

}
