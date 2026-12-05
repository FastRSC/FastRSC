package fastrsc.content.plugins.authentic.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Cow implements UseNpcTrigger {

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.COW_DAIRY.id() && item.getCatalogId() == ItemId.BUCKET.id() || npc.getID() == NpcId.COW_ATTACKABLE.id() && item.getCatalogId() == ItemId.BUCKET.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		npc.resetPath();
		thinkbubble(script, item);
		if (player.getCarriedItems().getInventory().hasInInventory(item.getCatalogId())) {
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.MILK.id()));
		}
		mes(script, "You milk the cow");
		delay(script, 5);
	}
}
