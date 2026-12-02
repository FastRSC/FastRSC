package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.plugins.triggers.SpellNpcTrigger;

import static fastrsc.content.api.plugins.Functions.delay;
import fastrsc.content.runtime.Script;

public class SalarinTheTwistedMageAI implements SpellNpcTrigger {

	/*
	 * Player maging Salarin the twisted AI - Just to degenerate ATTACK AND STRENGTH if over 2 in said skill.
	 */

	@Override
	public boolean blockSpellNpc(Player player, Npc n) {
		return n.getID() == NpcId.SALARIN_THE_TWISTED.id() && (player.getSkills().getLevel(Skill.ATTACK.id()) > 2 || player.getSkills().getLevel(Skill.STRENGTH.id()) > 2);
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.SALARIN_THE_TWISTED.id() && (player.getSkills().getLevel(Skill.ATTACK.id()) > 2 || player.getSkills().getLevel(Skill.STRENGTH.id()) > 2)) {
			if (!player.withinRange(n, 5))
				return;
			n.getUpdateFlags().setChatMessage(new ChatMessage(n, "Amshalaraz Nithcosh dimarilo", player));
			delay(script);
			player.message("You suddenly feel much weaker");
			boolean sendUpdate = player.getClientLimitations().supportsSkillUpdate;
			player.getSkills().setLevel(Skill.ATTACK.id(), 0, sendUpdate);
			player.getSkills().setLevel(Skill.STRENGTH.id(), 0, sendUpdate);
			if (!sendUpdate) {
				player.getSkills().sendUpdateAll();
			}
		}
	}
}
