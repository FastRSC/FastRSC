package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ScotRuth implements
	TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (player.getCache().hasKey("scotruth_to_chaos_altar")) {
			player.message("Thanks for yer business. The tunnel's just over there");
		} else {
			int tick = config(script).GAME_TICK;
			npcsay(script, player, n, "Hey, " + player.getUsername() + "!",
				"You like savin' time? I can help",
				"Took me a while, but I just finished this here tunnel",
				"If yer lookin to reach the chaos altar, there's no better way",
				"For a small 200,000gp investment, I'll let ye use it forever",
				"What do ya say? Do we have a deal?"
				);
			int choice = multi(script, player, n, "Yes", "No, 200,000gp is a rip-off");
			if (choice == 0) {
				if (ifheld(player, ItemId.COINS.id(), 200000)) {
					npcsay(script, player, n, "Excellent. Keep in mind ye'll appear in the deep wilderness",
						"and ye can't use this tunnel te come back");
					// The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 200000)) == -1) return;
					player.getCache().store("scotruth_to_chaos_altar", true);
				} else {
					npcsay(script, player, n, "Come back with the money and you've a deal, lad");
				}
			} else if (choice == 1) {
				npcsay(script, player, n, "Suit yerself.");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SCOTRUTH.id();
	}
}
