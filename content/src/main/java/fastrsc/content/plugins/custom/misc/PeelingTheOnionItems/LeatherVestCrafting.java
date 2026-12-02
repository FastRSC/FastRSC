package fastrsc.content.plugins.custom.misc.PeelingTheOnionItems;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;

import static fastrsc.content.api.plugins.Functions.compareItemsIds;
import static fastrsc.content.api.plugins.Functions.give;
import static fastrsc.content.api.plugins.RuneScript.mes;
import fastrsc.content.runtime.Script;

public class LeatherVestCrafting implements UseInvTrigger {
	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (player.getCarriedItems().remove(new Item(ItemId.LEATHER_ARMOUR.id(), 1)) != -1) {
			give(player, ItemId.LEATHER_VEST.id(), 1);
			mes(script, "You slash the leather armour up into a fashionable vest");
			player.incExp(Skill.CRAFTING.id(), 8, true);
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return player.getConfig().WANT_CUSTOM_QUESTS && compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.LEATHER_ARMOUR.id());
	}
}
