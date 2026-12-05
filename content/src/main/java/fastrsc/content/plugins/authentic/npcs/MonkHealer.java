package fastrsc.content.plugins.authentic.npcs;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MonkHealer implements TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "Greetings traveller");
		int option = multi(script, player, n, false, //do not send over
			"Can you heal me? I'm injured", "Isn't this place built a bit out the way?");
		if (option == 0) {
			say(script, player, n, "Can you heal me?", "I'm injured");
			npcsay(script, player, n, "Ok");
			mes(script, "The monk places his hands on your head");
			delay(script, 3);
			mes(script, "You feel a little better");
			delay(script, 3);
			int newHp = getCurrentLevel(player, Skill.HITS.id()) + 5;
			boolean sendUpdate = player.getClientLimitations().supportsSkillUpdate;
			if (newHp > getMaxLevel(player, Skill.HITS.id())) {
				newHp = getMaxLevel(player, Skill.HITS.id());
			}
			player.getSkills().setLevel(Skill.HITS.id(), newHp, sendUpdate);
			if (!sendUpdate) {
				player.getSkills().sendUpdateAll();
			}
		} else if (option == 1) {
			say(script, player, n, "Isn't this place built a bit out the way?");
			npcsay(script, player, n, "We like it that way",
					"We get disturbed less",
					"We still get rather a large amount of travellers",
					"looking for sanctuary and healing here as it is");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MONK.id() || n.getID() == NpcId.ABBOT_LANGLEY.id();
	}
}
