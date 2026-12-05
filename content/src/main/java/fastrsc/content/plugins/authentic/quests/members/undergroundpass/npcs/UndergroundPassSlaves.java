package fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class UndergroundPassSlaves implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return inArray(n.getID(), NpcId.SLAVE_1.id(), NpcId.SLAVE_2.id(), NpcId.SLAVE_3.id(),
				NpcId.SLAVE_4.id(), NpcId.SLAVE_5.id(), NpcId.SLAVE_6.id(), NpcId.SLAVE_7.id());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (inArray(n.getID(), NpcId.SLAVE_1.id(), NpcId.SLAVE_2.id(), NpcId.SLAVE_3.id(),
				NpcId.SLAVE_4.id(), NpcId.SLAVE_5.id(), NpcId.SLAVE_6.id(), NpcId.SLAVE_7.id())) {
			player.message("the man seems to be in a weak state of mind");
			switch (NpcId.getById(n.getID())) {
				case SLAVE_1:
					say(script, player, n, "hello");
					npcsay(script, player, n, "Eating me...they keep eating me!",
						"Eating me from the inside. Please stop  them eating me",
						"... I can feel them wriggling around inside me right now",
						"... please  stop them!");
					n.startCombat(player);
					break;
				case SLAVE_2:
					say(script, player, n, "hi");
					npcsay(script, player, n, "Blood, blood... never enough blood to go round",
						"When I lift up my arm like this,it all pours back into my body",
						"I hope it remembers to go back inside my arm",
						"And don't even ask me about my legs..",
						"how much blood are they going to need?",
						"Blood is important",
						"We must offer it to Zamorak every day as proof of our devotion",
						"I just hope I don't run out.");
					player.message("the prisoner has clearly been here too long");
					break;
				case SLAVE_3:
					say(script, player, n, "hello, are you ok?");
					npcsay(script, player, n, "Oh yes, you're a fine one. Nice red cheeks, shiny hair",
						"Let's see now, some potatoes, some cabbage,",
						"maybe half a clove of garlic",
						"...yes  I think you'd  make a fine soup",
						"You don't mind do you?");
					say(script, player, n, "actually i do");
					npcsay(script, player, n, "You're welcome to have some with me of course.");
					n.startCombat(player);
					break;
				case SLAVE_4:
					say(script, player, n, "hi");
					npcsay(script, player, n, "Mwaarrr fnnntchh. Gbpp dng sktd delp?");
					say(script, player, n, "pardon?");
					npcsay(script, player, n, "Kjp lar falut: Gbpp dng sktd delp?");
					say(script, player, n, "sorry, i dont under..");
					npcsay(script, player, n, "Mwaarrr fnnntchh. Gbpp dng sktd delp?",
						"GBPP DNG SKTD DELP! GBPP DNG SKTD DELP!");
					n.startCombat(player);
					break;
				case SLAVE_5:
					say(script, player, n, "hi");
					npcsay(script, player, n, "Kill the villagers, burn them all- every last one",
						"I want nothing to survive: nothing but the sweet smell of burning flesh");
					say(script, player, n, "you're ill");
					npcsay(script, player, n, "What's that - you've never smelt it before",
						"Well, let's just say that it's an acquired taste");
					n.startCombat(player);
					break;
				case SLAVE_6:
					say(script, player, n, "hello");
					npcsay(script, player, n, "Danger, everywhere danger! But not from man nor beast-",
						"no this is the danger that is inside you.",
						"Bring it out, nurture it, cherish it",
						"Stroke it like you would stroke a wounded bird-",
						"then strangle it before it takes hold of your very being",
						"Don't say I didn't warn you");
					break;
				case SLAVE_7:
					say(script, player, n, "hello");
					npcsay(script, player, n, "What's that...is that a dagger I see before me?",
						"Why should I bear the slings and arrows of outrageous fortune",
						"for what is a man but this quintessence of dust?",
						"And so I say goodnight sweet prince. The rest is silence.");
					break;
				default:
					break;
			}
		}
	}
}
