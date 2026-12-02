package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class CrystalChest implements OpLocTrigger, UseLocTrigger {

	private final int CRYSTAL_CHEST = 248;
	private final int CRYSTAL_CHEST_OPEN = 247;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == CRYSTAL_CHEST;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == CRYSTAL_CHEST) {
			player.message("the chest is locked");
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return item.getCatalogId() == ItemId.CRYSTAL_KEY.id() && obj.getID() == CRYSTAL_CHEST;
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (item.getCatalogId() == ItemId.CRYSTAL_KEY.id() && obj.getID() == CRYSTAL_CHEST) {
			if (player.getCarriedItems().remove(new Item(ItemId.CRYSTAL_KEY.id())) == -1) return;

			int respawnTime = (int) config(script).scaledGameMs(1000);
			player.message("you unlock the chest with your key");
			changeloc(obj, respawnTime, CRYSTAL_CHEST_OPEN);
			player.message("You find some treasure in the chest");

			ArrayList<Item> loot = new ArrayList<Item>();
			loot.add(new Item(ItemId.UNCUT_DRAGONSTONE.id(), 1));
			int percent = DataConversions.random(script, 0, 10000);
			if (percent < 26) {
				loot.add(new Item(ItemId.RUNE_PLATE_MAIL_LEGS.id(), 1));
			} else if (percent < 132) {
				loot.add(new Item(ItemId.ADAMANTITE_SQUARE_SHIELD.id(), 1));
			} else if (percent < 407) {
				loot.add(new Item(ItemId.IRON_ORE_CERTIFICATE.id(), 30));
			} else if (percent < 733) {
				loot.add(new Item(ItemId.TOOTH_KEY_HALF.id(), 1));
				loot.add(new Item(ItemId.COINS.id(), 750));
			} else if (percent < 1084) {
				loot.add(new Item(ItemId.RUNITE_BAR.id(), 3));
			} else if (percent < 1451) {
				loot.add(new Item(ItemId.LOOP_KEY_HALF.id(), 1));
				loot.add(new Item(ItemId.COINS.id(), 750));
			} else if (percent < 1874) {
				loot.add(new Item(ItemId.RUBY.id(), 2));
				loot.add(new Item(ItemId.DIAMOND.id(), 2));
			} else if (percent < 2529) {
				loot.add(new Item(ItemId.COAL_CERTIFICATE.id(), 20));
			} else if (percent < 3302) {
				loot.add(new Item(ItemId.FIRE_RUNE.id(), 50));
				loot.add(new Item(ItemId.WATER_RUNE.id(), 50));
				loot.add(new Item(ItemId.AIR_RUNE.id(), 50));
				loot.add(new Item(ItemId.EARTH_RUNE.id(), 50));
				loot.add(new Item(ItemId.MIND_RUNE.id(), 50));
				loot.add(new Item(ItemId.BODY_RUNE.id(), 50));
				loot.add(new Item(ItemId.DEATH_RUNE.id(), 10));
				loot.add(new Item(ItemId.NATURE_RUNE.id(), 10));
				loot.add(new Item(ItemId.CHAOS_RUNE.id(), 10));
				loot.add(new Item(ItemId.LAW_RUNE.id(), 10));
				loot.add(new Item(ItemId.COSMIC_RUNE.id(), 10));
			} else if (percent < 4359) {
				loot.add(new Item(ItemId.RAW_SWORDFISH_CERTIFICATE.id(), 1));
				loot.add(new Item(ItemId.COINS.id(), 1000));
			} else if (percent < 8328) {
				loot.add(new Item(ItemId.SPINACH_ROLL.id(), 1));
				loot.add(new Item(ItemId.COINS.id(), 2000));
			}
			for (Item i : loot) {
				if (i.getAmount() > 1 && !i.getDef(player.getWorld()).isStackable()) {
					for (int x = 0; x < i.getAmount(); x++) {
						var _ = player.getCarriedItems().getInventory().add(new Item(i.getCatalogId(), 1));
					}
				} else {
					var _ = player.getCarriedItems().getInventory().add(i);
				}
			}
		}
	}

}
