package fastrsc.content.plugins.custom.minigames.pets;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class BabyBlueDragon implements UseNpcTrigger {

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.BABY_BLUE_DRAGON.id() && item.getCatalogId() == ItemId.A_GLOWING_RED_CRYSTAL.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (config(script).WANT_PETS) {
			npc.resetPath();
			//npc.resetRange();
			npc.face(player);
			player.face(npc);
			thinkbubble(script, item);
			player.message("You attempt to put the baby blue dragon in the crystal.");
			delay(script, 2);
			/*Npc nearbyNpc = getMultipleNpcsInArea(player, 5, NpcId.BABY_BLUE_DRAGON.id(), NpcId.BLUE_DRAGON.id(), NpcId.RED_DRAGON.id(), NpcId.DRAGON.id());
			if (nearbyNpc != null) {
				int selected = npc.getRandom().nextInt(5);
				if (selected == 0)
					npcYell(player, nearbyNpc, "roar!");
				else if (selected == 1)
					npcYell(player, nearbyNpc, "grrrr!");
				else if (selected == 2)
					npcYell(player, nearbyNpc, "growl!");
				else if (selected == 3)
					npcYell(player, nearbyNpc, "grr!");
				else if (selected == 4) {
					npcYell(player, nearbyNpc, "roar!");
				} else if (selected == 5) {
					npcYell(player, nearbyNpc, "grrrarrr!");
				}
				message(player, 1300, "The nearby " + (nearbyNpc.getDef().getName().contains("dragon") ? nearbyNpc.getDef().getName() : "" + nearbyNpc.getDef().getName().toLowerCase()) + " take a sudden dislike to you.");
				nearbyNpc.setChasing(player);
				//transform(nearbyNpc, 11, true);
				//attack(npc, nearbyNpc);
			}*/
			if (random(script, 0, 4) != 0) {
				player.message("You catch the baby blue dragon in the crystal.");
				// The crystal may be gone by the end of the attempt, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.A_GLOWING_RED_CRYSTAL.id())) == -1) return;
				give(player, ItemId.A_RED_CRYSTAL.id(), 1);
				npc.remove();
			} else {
				player.message("The baby blue dragon manages to get away from you!");
			}
		}
	}
}
