package fastrsc.content.plugins.custom.skills.runecraft;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.authentic.skills.mining.Mining;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class RawRuneStone implements OpLocTrigger {
	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 1227;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		int axeID = Mining.getAxe(player);
		if (axeID < 0) {
			mes(script, "You need a pickaxe to mine rune stones");
			delay(script, 3);
			return;
		}

		if (player.getCarriedItems().getInventory().full()) {
			mes(script, "You cannot mine rune stone with a full inventory.");
			delay(script, 3);
			return;
		}

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = player.getCarriedItems().getInventory().getFreeSlots();
		}

		startbatch(script, repeat);
		batchRuneStone(script, player);
	}

	private void batchRuneStone(Script script, Player player) {
		player.playSound("mine");
		thinkbubble(script, new Item(ItemId.IRON_PICKAXE.id()));
		give(player, ItemId.RUNE_STONE.id(), 1);
		player.incExp(Skill.MINING.id(), 20, true);
		delay(script);

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchRuneStone(script, player);
		}
	}
}
