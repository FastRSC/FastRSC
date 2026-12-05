package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.Constants;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.model.container.CarriedItems;
import fastrsc.content.api.model.container.Equipment;
import fastrsc.content.api.model.container.Inventory;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DragonstoneAmulet implements OpInvTrigger, UseLocTrigger {
	private static final int FOUNTAIN_OF_HEROES = 282;

	@Override
	public boolean blockOpInv(final Player player, final Integer invIndex, final Item item, final String command) {
		return item.getCatalogId() == ItemId.CHARGED_DRAGONSTONE_AMULET.id();
	}

	@Override
	public void onOpInv(Script script, final Player player, final Integer invIndex, final Item item, final String command) {
		if (item.getCatalogId() != ItemId.CHARGED_DRAGONSTONE_AMULET.id()) return;

		int chargesRemaining = -1;

		player.message("You rub the amulet");
		delay(script);
		if (config(script).IMPROVED_ITEM_OBJECT_NAMES) {
			if (!player.getCache().hasKey("charged_ds_amulet")) {
				chargesRemaining = 4;
			} else {
				chargesRemaining = 4 - player.getCache().getInt("charged_ds_amulet");
			}
			mes(script, "Your amulet has " + chargesRemaining + (chargesRemaining == 1 ? " charge" : " charges") + " remaining.");
			delay(script);
		}
		player.message("Where would you like to teleport to?");

		final String[] menuOptions = new String[]{"Edgeville", "Karamja", "Draynor village", "Al Kharid", "Nowhere"};
		final int menuOption = multi(script, player, menuOptions); // Show menu and wait for selection
		if (menuOption < 0 || menuOption >= menuOptions.length) return;

		if (player.getLocation().wildernessLevel() >= Constants.GLORY_TELEPORT_LIMIT || player.getLocation().isInFisherKingRealm()
			|| player.getLocation().isInsideGrandTreeGround()
			|| (player.getLocation().inModRoom() && !player.isAdmin())) {
			player.message("A mysterious force blocks your teleport!");
			player.message("You can't use this teleport after level 30 wilderness");
			return;
		}

		if (player.getCarriedItems().getInventory().countId(ItemId.ANA_IN_A_BARREL.id()) > 0) {
			mes(script, "You can't teleport while holding Ana,");
			delay(script, 3);
			mes(script, "It's just too difficult to concentrate.");
			delay(script, 3);
			return;
		}

		if (menuOption == 4) { // Nowhere
			player.message("Nothing interesting happens");
			return;
		}

		final CarriedItems carriedItems = player.getCarriedItems();

		if (player.getLocation().inKaramja() && carriedItems.hasCatalogID(ItemId.KARAMJA_RUM.id())) {
			final Item karamjaRum = new Item(ItemId.KARAMJA_RUM.id());
			do {
				if (carriedItems.remove(karamjaRum) == -1) break;
			} while (carriedItems.hasCatalogID(ItemId.KARAMJA_RUM.id()));
		}

		if (carriedItems.hasCatalogID(ItemId.PLAGUE_SAMPLE.id())) {
			player.message("the plague sample is too delicate...");
			player.message("it disintegrates in the crossing");
			final Item plagueSample = new Item(ItemId.PLAGUE_SAMPLE.id());
			do {
				if (carriedItems.remove(plagueSample) == -1) break;
			} while (carriedItems.hasCatalogID(ItemId.PLAGUE_SAMPLE.id()));
		}

		switch (menuOption) {
			case 0: // Edgeville
				player.teleport(226, 447, true);
				break;
			case 1: // Karamja
				player.teleport(360, 696, true);
				break;
			case 2: // Draynor Village
				player.teleport(214, 632, true);
				break;
			case 3: // Al Kharid
				player.teleport(72, 696, true);
				break;
			default:
				assert false : "DragonstoneAmulet menu option out of range: " + menuOption;
		}

		if (config(script).IMPROVED_ITEM_OBJECT_NAMES) {
			chargesRemaining--;
			mes(script, "You rub your amulet and teleport to " + menuOptions[menuOption]);
			delay(script);
			if (chargesRemaining > 1) {
				mes(script, "Your amulet now has " + chargesRemaining + " charges remaining");
			} else if (chargesRemaining == 1) {
				mes(script, "Your amulet now has 1 charge remaining");
			} else {
				mes(script, "You feel the power leave your amulet as it reverts to its uncharged state.");
			}
			delay(script);
		}

		if (!player.getCache().hasKey("charged_ds_amulet")) {
			player.getCache().set("charged_ds_amulet", 1);
			return;
		}

		final int rubCount = player.getCache().getInt("charged_ds_amulet") + 1;

		if (rubCount < 4) {
			player.getCache().put("charged_ds_amulet", rubCount);
			return;
		}

		player.getCache().remove("charged_ds_amulet");

		final ItemDefinition itemDef = item.getDef(player.getWorld());

		if (player.getConfig().WANT_EQUIPMENT_TAB) {
			if (carriedItems.getEquipment().hasEquipped(item.getCatalogId())) {
				final Equipment equipment = carriedItems.getEquipment();
				final Item neckItem = equipment.getNeckItem();

				if (neckItem != null && neckItem.getCatalogId() == ItemId.CHARGED_DRAGONSTONE_AMULET.id()) {
					if (equipment.remove(neckItem, 1) != -1) {
						var _ = equipment.add(new Item(ItemId.DRAGONSTONE_AMULET.id()));
						player.updateWornItems(itemDef.getWieldPosition(), itemDef.getAppearanceId(), itemDef.getWearableId(),
							true);
					}
				}
			} else if (carriedItems.remove(new Item(ItemId.CHARGED_DRAGONSTONE_AMULET.id())) != -1) {
				var _ = carriedItems.getInventory().add(new Item(ItemId.DRAGONSTONE_AMULET.id()));
			}
		} else {
			if (item.isWielded()) {
				item.setWielded(false);
				player.updateWornItems(itemDef.getWieldPosition(),
					player.getSettings().getAppearance().getSprite(itemDef.getWieldPosition()));
			}

			if (carriedItems.remove(new Item(ItemId.CHARGED_DRAGONSTONE_AMULET.id())) != -1) {
				var _ = carriedItems.getInventory().add(new Item(ItemId.DRAGONSTONE_AMULET.id()));
			}
		}

		ActionSender.sendEquipmentStats(player, itemDef.getWieldPosition());
		player.getUpdateFlags().setAppearanceChanged(true);
	}

	@Override
	public boolean blockUseLoc(final Player player, final GameObject obj, final Item item) {
		return obj.getID() == FOUNTAIN_OF_HEROES && item.getCatalogId() == ItemId.DRAGONSTONE_AMULET.id();
	}

	@Override
	public void onUseLoc(Script script, final Player player, final GameObject obj, final Item item) {
		if (obj.getID() == FOUNTAIN_OF_HEROES && item.getCatalogId() == ItemId.DRAGONSTONE_AMULET.id()) {
			int repeat = 1;
			if (player.getConfig().BATCH_PROGRESSION) {
				repeat = player.getCarriedItems().getInventory().countId(item.getCatalogId());
			}
			startbatch(script, repeat);
			batchAmuletCharge(script, player, item);
		}
	}

	private void batchAmuletCharge(Script script, final Player player, Item item) {
		final Inventory inventory = player.getCarriedItems().getInventory();

		item = inventory.get(inventory.getLastIndexById(item.getCatalogId(), Optional.of(false)));

		player.message("You dip the amulet in the fountain");
		delay(script, 2);

		if (player.getCarriedItems().remove(item) != -1) {
			var _ = inventory.add(new Item(ItemId.CHARGED_DRAGONSTONE_AMULET.id()));
		}

		mes(script, "You feel more power emanating from it than before");
		delay(script, 3);
		mes(script, "you can now rub this amulet to teleport");
		delay(script, 3);
		mes(script, "Though using it to much means you will need to recharge it");
		delay(script, 3);
		player.message("It now also means you can find more gems when mining");

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchAmuletCharge(script, player, item);
		}
	}
}
