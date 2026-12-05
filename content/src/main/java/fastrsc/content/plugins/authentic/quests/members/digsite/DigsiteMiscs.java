package fastrsc.content.plugins.authentic.quests.members.digsite;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.DropObjTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DigsiteMiscs implements DropObjTrigger {

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return DataConversions.inArray(new int[] {ItemId.UNIDENTIFIED_LIQUID.id(), ItemId.NITROGLYCERIN.id(),
				ItemId.MIXED_CHEMICALS_1.id(), ItemId.MIXED_CHEMICALS_2.id(), ItemId.EXPLOSIVE_COMPOUND.id()}, item.getCatalogId());
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		if (item.getCatalogId() == ItemId.UNIDENTIFIED_LIQUID.id()) {
			player.message("bang!");
			var _ = player.getCarriedItems().remove(new Item(ItemId.UNIDENTIFIED_LIQUID.id()));
			player.damage((int) (getCurrentLevel(player, Skill.HITS.id()) * 0.3D + 5));
			say(script, player, null, "Ow!");
			player.message("The liquid exploded!");
			player.message("You were injured by the burning liquid");
		}
		else if (item.getCatalogId() == ItemId.MIXED_CHEMICALS_1.id() || item.getCatalogId() == ItemId.MIXED_CHEMICALS_2.id()) {
			player.message("bang!");
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
			player.damage((int) (getCurrentLevel(player, Skill.HITS.id()) / 2 + 6));
			say(script, player, null, "Ow!");
			player.message("The chemicals exploded!");
			player.message("You were injured by the exploding liquid");
		}
		else if (item.getCatalogId() == ItemId.NITROGLYCERIN.id()) {
			player.message("bang!");
			var _ = player.getCarriedItems().remove(new Item(ItemId.NITROGLYCERIN.id()));
			player.damage((int) (getCurrentLevel(player, Skill.HITS.id()) / 2 - 3));
			say(script, player, null, "Ow!");
			player.message("The nitroglycerin exploded!");
			player.message("You were injured by the exploding liquid");
		}
		else if (item.getCatalogId() == ItemId.EXPLOSIVE_COMPOUND.id()) {
			mes(script, "bang!");
			delay(script, 3);
			var _ = player.getCarriedItems().remove(new Item(ItemId.EXPLOSIVE_COMPOUND.id()));
			player.damage(61);
			say(script, player, null, "Ow!");
			player.message("The compound exploded!");
			player.message("You were badly injured by the exploding liquid");
		}
	}
}
