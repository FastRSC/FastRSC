package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Sheep implements UseNpcTrigger {

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.SHEEP.id() && item.getCatalogId() == ItemId.SHEARS.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		npc.resetPath();

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = player.getCarriedItems().getInventory().getFreeSlots();
		}

		startbatch(script, repeat);
		batchShear(script, player, item);
	}

	private void batchShear(Script script, Player player, Item item) {
		thinkbubble(script, item);
		player.message("You attempt to shear the sheep");

		if (random(script, 0, 4) != 0) {
			player.message("You get some wool");
			give(player, ItemId.WOOL.id(), 1);
		} else {
			player.message("The sheep manages to get away from you!");
			return;
		}

		delay(script, 2);

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchShear(script, player, item);
		}
	}
}
