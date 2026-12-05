package fastrsc.content.plugins.authentic.skills.cooking;

import fastrsc.content.api.constants.*;
import fastrsc.content.api.external.ItemCookingDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.minigames.ArmyOfObscurity;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Arrays;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ObjectCooking implements UseLocTrigger {
	@Override
	public void onUseLoc(Script script, Player owner, GameObject object, Item item) {
		if (object.getID() == SceneryId.COOKS_RANGE.id() && owner.getQuestStage(Quests.COOKS_ASSISTANT) > -1) {
			Npc cook = ifnearvisnpc(script, owner, NpcId.COOK.id(), 20);
			if (cook != null) {
				npcsay(script, owner, cook, "Hey! Who said you could use that?");
			}
		} else
			handleCooking(script, item, owner, object);
	}

	private void handleCooking(Script script, final Item item, Player player,
							   final GameObject object) {

		// Tutorial Meat
		if (object.getID() == SceneryId.RANGE_TUTORIAL_ISLAND.id()) {
			if (item.getCatalogId() == ItemId.RAW_RAT_MEAT.id()) {
				thinkbubble(script, item);
				player.playSound("cooking");
				player.playerServerMessage(MessageType.QUEST, "You cook the meat on the stove...");
				if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 25) {
					player.playerServerMessage(MessageType.QUEST, "You accidentally burn the meat");
					// The trigger's item is still carried at the plugin's first run (design §2, U178).
					var _ = player.getCarriedItems().remove(new Item(ItemId.RAW_RAT_MEAT.id()));
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BURNTMEAT.id()));
					delay(script);
					mes(script, "sometimes you will burn food");
					delay(script, 3);
					mes(script, "As your cooking level increases this will happen less");
					delay(script, 3);
					mes(script, "Now speak to the cooking instructor again");
					delay(script, 3);
					player.getCache().set("tutorial", 30);
				} else if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 30) {
					final ItemCookingDef cookingDef = item.getCookingDef(player.getWorld());
					player.playerServerMessage(MessageType.QUEST, "The meat is now nicely cooked");
					mes(script, "Now speak to the cooking instructor again");
					delay(script, 3);
					// The meat may be gone by the end of the wait, a deliberate deviation (design §2, U179).
					if (!ifheld(player, ItemId.RAW_RAT_MEAT.id(), 1)) return;
					player.incExp(Skill.COOKING.id(), cookingDef.getExp(), true);
					player.getCache().set("tutorial", 31);
					var _ = player.getCarriedItems().remove(new Item(ItemId.RAW_RAT_MEAT.id()));
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.COOKEDMEAT.id()));

				} else {
					//per-wiki says rest of meats are burned
					player.playerServerMessage(MessageType.QUEST, "You accidentally burn the meat");
					// The trigger's item is still carried at the plugin's first run (design §2, U178).
					var _ = player.getCarriedItems().remove(new Item(ItemId.RAW_RAT_MEAT.id()));
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BURNTMEAT.id()));
				}
			} else {
				player.message("Nothing interesting happens");
			}
			return;
		}

		// Raw Oomlie Meat (Always burn)
		else if (item.getCatalogId() == ItemId.RAW_OOMLIE_MEAT.id()) {
			if (object.getID() == SceneryId.FIRE.id() || object.getID() == SceneryId.FIREPLACE.id()) {
				mes(script, "You cook the meat on the fire...");
				delay(script, 3);
			}
			else {
				mes(script, "You cook the meat on the stove...");
				delay(script, 3);
			}
			delay(script, 2);
			// The meat may be gone by the end of the wait, a deliberate deviation (design §2, U179).
			if (player.getCarriedItems().remove(new Item(ItemId.RAW_OOMLIE_MEAT.id())) == -1) return;
			give(player, ItemId.BURNTMEAT.id(), 1);
			mes(script, "This meat is too delicate to cook like this.");
			delay(script, 2);
			mes(script, "Perhaps you can wrap something around it to protect it from the heat.");
			delay(script, 2);
		}

		// Poison (Hazeel Cult)
		else if (item.getCatalogId() == ItemId.POISON.id() && object.getID() == SceneryId.RANGE_CARNILLEAN.id() && object.getX() == 618 && object.getY() == 3453) {
			if (player.getQuestStage(Quests.THE_HAZEEL_CULT) == 3 && player.getCache().hasKey("evil_side")) {
				mes(script, "you poor the poison into the hot pot");
				delay(script, 3);
				mes(script, "the poison desolves into the soup");
				delay(script, 3);
				// The poison may be gone by the end of the wait, a deliberate deviation (design §2, U182).
				if (player.getCarriedItems().remove(new Item(ItemId.POISON.id())) == -1) return;
				player.updateQuestStage(Quests.THE_HAZEEL_CULT, 4);
			} else {
				player.message("nothing interesting happens");
			}
		} else if (item.getCatalogId() == ItemId.UNCOOKED_SWAMP_PASTE.id()) {
			cookMethod(script, player, ItemId.UNCOOKED_SWAMP_PASTE.id(), ItemId.SWAMP_PASTE.id(), false, "you warm the paste over the fire", "it thickens into a sticky goo");
		} else if (item.getCatalogId() == ItemId.SEAWEED.id()) { // Seaweed (Glass)
			cookMethod(script, player, ItemId.SEAWEED.id(), ItemId.SODA_ASH.id(), true, "You put the seaweed on the "
				+ object.getGameObjectDef().getName().toLowerCase(), "The seaweed burns to ashes");
		} else if (item.getCatalogId() == ItemId.COOKEDMEAT.id()) { // Cooked meat to get burnt meat
			if (player.getQuestStage(Quests.WITCHS_POTION) != -1) {
				thinkbubble(script, item);
				mes(script, cookingOnMessage(player, item, object, false));
				delay(script, 3);
				// The meat may be gone by the end of the wait, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.COOKEDMEAT.id())) == -1) return;
				give(player, ItemId.BURNTMEAT.id(), 1);
				player.playerServerMessage(MessageType.QUEST, "you burn the meat");
			} else {
				player.message("Nothing interesting happens");
			}
		} else if (item.getCatalogId() == ItemId.NECRONOMICON.id()) {
			ArmyOfObscurity.burnNecronomicon(script, player);
			return;
		} else {
			final ItemCookingDef cookingDef = item.getCookingDef(player.getWorld());
			if (cookingDef == null) {
				player.message("Nothing interesting happens");
				return;
			}
			if (player.getSkills().getLevel(Skill.COOKING.id()) < cookingDef.getReqLevel()) {
				String itemName = item.getDef(player.getWorld()).getName().toLowerCase();
				itemName = itemName.startsWith("raw ") ? itemName.substring(4) :
					itemName.startsWith("uncooked ") ? itemName.substring(9) : itemName;
				player.playerServerMessage(MessageType.QUEST, "You need a cooking level of " + cookingDef.getReqLevel() + " to cook " + itemName);
				return;
			}

			// Some need a RANGE not a FIRE
			boolean needOven = false;
			int timeToCook = 3;
			if (isOvenFood(item)) {
				needOven = true;
				timeToCook = 5;
			}
			if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.COOKING_CAPE.id()))
				timeToCook *= 0.7;
			if ((object.getID() == SceneryId.FIRE.id() || object.getID() == SceneryId.FIREPLACE.id()) && needOven) {
				player.playerServerMessage(MessageType.QUEST, "You need a proper oven to cook this");
				return;
			}

			if (item.getCatalogId() == ItemId.RAW_OOMLIE_MEAT_PARCEL.id())
				player.message("You prepare to cook the Oomlie meat parcel.");
			else
				player.message(cookingOnMessage(player, item, object, needOven));

			int repeat = 1;
			if (config(script).BATCH_PROGRESSION) {
				repeat = player.getCarriedItems().getInventory().countId(item.getCatalogId(), Optional.of(false));
			}

			startbatch(script, repeat);
			batchCooking(script, player, item, timeToCook, cookingDef, object);
		}
	}

	private void batchCooking(Script script, Player player, Item item, int timeToCook, ItemCookingDef cookingDef, GameObject gameObject) {
		if (gameObject.isRemoved()) return;

		if (player.getSkills().getLevel(Skill.COOKING.id()) < cookingDef.getReqLevel()) {
			String itemName = item.getDef(player.getWorld()).getName().toLowerCase();
			itemName = itemName.startsWith("raw ") ? itemName.substring(4) :
				itemName.startsWith("uncooked ") ? itemName.substring(9) : itemName;
			player.playerServerMessage(MessageType.QUEST, "You need a cooking level of " + cookingDef.getReqLevel() + " to cook " + itemName);
			return;
		}
		Item cookedFood = new Item(cookingDef.getCookedId());
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 2
				&& player.getFatigue() >= player.MAX_FATIGUE) {
				player.message("You are too tired to cook this food");
				return;
			}
		}
		item = player.getCarriedItems().getInventory().get(
			player.getCarriedItems().getInventory().getLastIndexById(item.getCatalogId(), Optional.of(false))
		);
		if (item == null) return;
		thinkbubble(script, item);
		player.playSound("cooking");
		delay(script, timeToCook);
		if (player.getCarriedItems().remove(item) > -1) {
			if (!Formulae.burnFood(script, player, item.getCatalogId(), player.getSkills().getLevel(Skill.COOKING.id()))
					|| item.getCatalogId() == ItemId.RAW_LAVA_EEL.id()
					|| (item.getCatalogId() == ItemId.UNCOOKED_PITTA_BREAD.id() && player.getSkills().getLevel(Skill.COOKING.id()) >= 58)) {
				var _ = player.getCarriedItems().getInventory().add(cookedFood);
				player.message(cookedMessage(player, cookedFood, isOvenFood(item)));
				player.incExp(Skill.COOKING.id(), cookingDef.getExp(), true);
			} else {
				var _ = player.getCarriedItems().getInventory().add(new Item(cookingDef.getBurnedId()));
				if (cookedFood.getCatalogId() == ItemId.COOKEDMEAT.id()) {
					player.playerServerMessage(MessageType.QUEST, "You accidentally burn the meat");
				} else {
					String food = cookedFood.getDef(player.getWorld()).getName().toLowerCase();
					food = food.contains("pie") ? "pie" : food;
					player.playerServerMessage(MessageType.QUEST, "You accidentally burn the " + food);
				}
			}

			// Repeat
			updatebatch(script);
			if (!ifinterrupted(script) && !isbatchcomplete(script)) {
				delay(script);
				batchCooking(script, player, item, timeToCook, cookingDef, gameObject);
			}
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		int[] ids = new int[]{SceneryId.FIRE.id(), SceneryId.RANGE.id(), SceneryId.COOKS_RANGE.id(), SceneryId.FIREPLACE.id(), SceneryId.RANGE_CARNILLEAN.id(), SceneryId.RANGE_TUTORIAL_ISLAND.id()};
		Arrays.sort(ids);
		if ((item.getCatalogId() == ItemId.RAW_OOMLIE_MEAT.id() || item.getCatalogId() == ItemId.SEAWEED.id()
				|| item.getCatalogId() == ItemId.UNCOOKED_SWAMP_PASTE.id() || item.getCatalogId() == ItemId.COOKEDMEAT.id())
				&& Arrays.binarySearch(ids, obj.getID()) >= 0) {
			return true;
		}
		if (item.getCatalogId() == ItemId.POISON.id() && obj.getID() == SceneryId.RANGE_CARNILLEAN.id() && obj.getX() == 618 && obj.getY() == 3453) {
			return true;
		}
		// Gnome Cooking Items
		if (item.getCatalogId() == ItemId.GNOMEBATTA_DOUGH.id() || item.getCatalogId() == ItemId.GNOMEBOWL_DOUGH.id()
			|| item.getCatalogId() == ItemId.GNOMECRUNCHIE_DOUGH.id() || item.getCatalogId() == ItemId.GNOMEBATTA.id()
			|| item.getCatalogId() == ItemId.GNOMEBOWL.id() || item.getCatalogId() == ItemId.GNOMECRUNCHIE.id()
			|| item.getCatalogId() == ItemId.FULL_COCKTAIL_GLASS.id()) {
			return false;
		}
		if (item.getCatalogId() == ItemId.NECRONOMICON.id() && (obj.getID() == SceneryId.FIRE.id() || obj.getID() == SceneryId.FIREPLACE.id())) {
			return true;
		}
		final ItemCookingDef cookingDef = item.getCookingDef(player.getWorld());
		return cookingDef != null && Arrays.binarySearch(ids, obj.getID()) >= 0;
	}

	private void cookMethod(Script script, final Player player, final int itemID, final int product, final boolean hasBubble, final String... messages) {
		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = player.getCarriedItems().getInventory().countId(itemID, Optional.of(false));
		}

		startbatch(script, repeat);
		batchInedibleCooking(script, player, itemID, product, hasBubble, messages);
	}

	private void batchInedibleCooking(Script script, Player player, int itemID, int product, boolean hasBubble, String... messages) {
		if (player.getCarriedItems().hasCatalogID(itemID, Optional.of(false))) {
			if (hasBubble)
				thinkbubble(script, new Item(itemID));
			player.playSound("cooking");
			mes(script, messages);
			var _ = player.getCarriedItems().remove(new Item(itemID));
			give(player, product, 1);
		} else {
			player.message("You don't have all the ingredients");
			return;
		}

		// TODO: Add back when `mes` is changed to not use a timer (if it ever is).
		// delay();
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchInedibleCooking(script, player, itemID, product, hasBubble, messages);
		}
	}

	private String cookingOnMessage(Player player, Item item, GameObject object, boolean needsOven) {
		String itemName = item.getDef(player.getWorld()).getName().toLowerCase();
		itemName = itemName.startsWith("raw ") ? itemName.substring(4) :
			itemName.contains("pie") ? "pie" :
				itemName.startsWith("uncooked ") ? itemName.substring(9) : itemName;
		boolean isGenMeat = Formulae.isGeneralMeat(item);
		if (isGenMeat)
			itemName = "meat";
		String message = "You cook the " + itemName + " on the " +
			((object.getID() == SceneryId.FIRE.id() || object.getID() == SceneryId.FIREPLACE.id()) ? "fire" : "stove") +
			(isGenMeat ? "..." : "");
		if (needsOven) {
			message = "You cook the " + itemName + " in the oven...";
		}

		return message;

	}

	private String cookedMessage(Player player, Item cookedFood, boolean needsOven) {
		String message = "The " + cookedFood.getDef(player.getWorld()).getName().toLowerCase() + " is now nicely cooked";
		if (cookedFood.getCatalogId() == ItemId.COOKEDMEAT.id()) {
			message = "The meat is now nicely cooked";
		}
		if (needsOven) {
			String cookedPastryFood = cookedFood.getDef(player.getWorld()).getName().toLowerCase();
			cookedPastryFood = cookedPastryFood.contains("pie") ? "pie" : cookedPastryFood;
			message = "You remove the " + cookedPastryFood + " from the oven";
		}
		return message;

	}

	private boolean isOvenFood(Item item) {
		return DataConversions.inArray(new int[]{
			ItemId.BREAD_DOUGH.id(), // Bread
			ItemId.UNCOOKED_APPLE_PIE.id(), // Apple Pie
			ItemId.UNCOOKED_MEAT_PIE.id(), // Meat Pie
			ItemId.UNCOOKED_REDBERRY_PIE.id(), // Redberry Pie
			ItemId.UNCOOKED_PUMPKIN_PIE.id(), // Pumpkin Pie (custom)
			ItemId.UNCOOKED_WHITE_PUMPKIN_PIE.id(), // White Pumpkin Pie (custom)
			ItemId.UNCOOKED_PIZZA.id(), // Pizza
			ItemId.UNCOOKED_CAKE.id(), // Cake
			ItemId.UNCOOKED_PITTA_BREAD.id(), // Pitta Bread
		}, item.getCatalogId());
	}
}
