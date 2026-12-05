package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Spells;
import fastrsc.content.api.external.SpellDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.handlers.SpellHandler;
import fastrsc.content.api.plugins.triggers.SpellInvTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class EnchantDragonstoneJewellery implements SpellInvTrigger {
	@Override
	public boolean blockSpellInv(Player player, Integer invIndex, Integer itemID, Spells spellEnum) {
		return (player.getConfig().WANT_EQUIPMENT_TAB && inArray(itemID, ItemId.DRAGONSTONE_CROWN.id(), ItemId.DRAGONSTONE_RING.id()) && spellEnum == Spells.ENCHANT_LVL5_AMULET);
	}

	@Override
	public void onSpellInv(Script script, Player player, Integer invIndex, Integer itemID, Spells spellEnum) {
		SpellDef spellDef = player.getWorld().getServer().getEntityHandler().getSpellDef(spellEnum);
		if (spellDef == null)
			return;
		int itemMakeID = 0;
		String jewelryType = "";
		int choice = -1;
		switch(ItemId.getById(itemID)) {
			case DRAGONSTONE_CROWN:
				player.message("What type of dragonstone crown would you like to make?");
				delay(script);
				jewelryType = "crown";
				choice = multi(script, player, "Crown of the Herbalist", "Crown of the Occult");
				if (choice == 0) {
					itemMakeID = ItemId.CROWN_OF_THE_HERBALIST.id();
				} else if (choice == 1) {
					itemMakeID = ItemId.CROWN_OF_THE_OCCULT.id();
				} else {
					return;
				}
				break;
			case DRAGONSTONE_RING:
				player.message("What type of dragonstone ring would you like to make?");
				delay(script);
				jewelryType = "ring";
				choice = multi(script, player, "Ring of Wealth", "Ring of Avarice");
				if (choice == 0) {
					itemMakeID = ItemId.RING_OF_WEALTH.id();
				} else if (choice == 1) {
					itemMakeID = ItemId.RING_OF_AVARICE.id();
				} else {
					return;
				}
				break;
		}
		// The jewel may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
		if (!ifheld(player, itemID, 1)) return;
		if (!SpellHandler.checkAndRemoveRunes(player, spellDef)) {
			return;
		}
		if (player.getCarriedItems().remove(new Item(itemID)) == -1) return;
		var _ = player.getCarriedItems().getInventory().add(new Item(itemMakeID));
		SpellHandler.finalizeSpell(player, spellDef, "You succesfully enchant the " + jewelryType);
	}
}
