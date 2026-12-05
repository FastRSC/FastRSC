package fastrsc.content.plugins.authentic.skills.smithing;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.external.ItemSmithingDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.minigames.ABoneToPick;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MathUtil;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Smithing implements UseLocTrigger {

	private final int DORICS_ANVIL = 177;
	private final int ANVIL = 50;
	private final int LAVA_ANVIL = 1285;

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == ANVIL
			|| obj.getID() == DORICS_ANVIL
			|| obj.getID() == LAVA_ANVIL;
	}

	@Override
	public void onUseLoc(Script script, final Player player, GameObject obj, final Item item) {
		if ((obj.getID() == DORICS_ANVIL || obj.getID() == ANVIL)
			&& item.getCatalogId() == ItemId.ALUMINIUM_BAR.id()) {
			ABoneToPick.makeAluminiumCog(script, player);
			return;
		}

		if (obj.getID() == LAVA_ANVIL) {
			if (player.getCache().hasKey("miniquest_dwarf_youth_rescue")
			&& player.getCache().getInt("miniquest_dwarf_youth_rescue") == 2) {
				if (item.getCatalogId() == ItemId.DRAGON_BAR.id()) {
					if (!player.getCarriedItems().getInventory().hasInInventory(ItemId.HAMMER.id()))
					{
						player.message("You need a hammer to do that");
						return;
					}
					if (getCurrentLevel(player, Skill.SMITHING.id()) < 90) {
						player.message("You need 90 smithing to work dragon metal");
						return;
					}
					if (player.getCarriedItems().remove(new Item(ItemId.DRAGON_BAR.id())) > -1) {
						give(player, ItemId.DRAGON_METAL_CHAIN.id(), 50);
						player.incExp(Skill.SMITHING.id(), 1000, true);
					}
				} else
					player.message("Nothing interesting happens");
			}
			return;
		}
		// Doric's Anvil
		if (obj.getID() == DORICS_ANVIL && !allowDorics(script, player)) return;

		if (!smithingChecks(obj, item, player)) return;

		beginSmithing(script, item, player);
	}

	private boolean allowDorics(Script script, Player player) {
		if (player.getQuestStage(Quests.DORICS_QUEST) > -1) {
			Npc doric = ifnearvisnpc(script, player, NpcId.DORIC.id(), 20);
			if (doric != null) {
				npcsay(script, player, doric, "Heh who said you could use that?");
			}
			//message likely not given out, see https://classic.runescape.wiki/w/Transcript:Doric?diff=79647&oldid=79230
			//player.message("You need to finish Doric's quest to use this anvil");
			return false;
		}
		return true;
	}

	private boolean smithingChecks(final GameObject obj, final Item item, final Player player) {

		// Not an anvil or Doric's Anvil...
		if (!(obj.getID() == 50 || obj.getID() == 177)) return false;

		if (!player.withinRange(obj, 1)) {
			return false;
		}

		// Using hammer with anvil.
		if (item.getCatalogId() == ItemId.HAMMER.id()) {
			player.message("To forge items use the metal you wish to work with the anvil");
			return false;
		}

		int minSmithingLevel = minSmithingLevel(item.getCatalogId());

		// Special Dragon Square Shield Case
		if (minSmithingLevel < 0 && item.getCatalogId() != ItemId.RIGHT_HALF_DRAGON_SQUARE_SHIELD.id() && item.getCatalogId() != ItemId.LEFT_HALF_DRAGON_SQUARE_SHIELD.id()) {
			player.message("Nothing interesting happens");
			return false;
		}

		int maxItemId = player.getConfig().RESTRICT_ITEM_ID;
		boolean worldSupportsGoldSmithing = !player.getConfig().LACKS_GOLD_SMITHING && MathUtil.maxUnsigned(maxItemId, ItemId.GOLDEN_BOWL.id()) == maxItemId;
		if (item.getCatalogId() == ItemId.GOLD_BAR.id() && !worldSupportsGoldSmithing) {
			player.message("Nothing interesting happens");
			return false;
		}

		if (player.getSkills().getLevel(Skill.SMITHING.id()) < minSmithingLevel) {
			if (item.getCatalogId() != ItemId.GOLD_BAR.id()) {
				player.message("You need at least level "
					+ minSmithingLevel + " smithing to work with "
					+ item.getDef(player.getWorld()).getName().toLowerCase().replaceAll("bar", ""));
			} else {
				// not entirely sure should give message here or this one is once Legends started
				// on OSRS the advice is to try to use furnace
				// Logg tested before legends but with level past 50 and was "You're not quite sure what to make from the gold.."
				player.message("You need at least level 50 smithing to work gold...");
			}
			return false;
		}

		if (player.getCarriedItems().getInventory().countId(ItemId.HAMMER.id(), Optional.of(false)) < 1) {
			player.playerServerMessage(MessageType.QUEST, "You need a hammer to work the metal with.");
			return false;
		}

		return true;
	}

	private void beginSmithing(Script script, final Item item, final Player player) {

		// Combining Dragon Square Shield Halves
		if (item.getCatalogId() == ItemId.RIGHT_HALF_DRAGON_SQUARE_SHIELD.id() || item.getCatalogId() == ItemId.LEFT_HALF_DRAGON_SQUARE_SHIELD.id()) {
			attemptDragonSquareCombine(script, item, player);
			return;
		}

		int maxItemId = player.getConfig().RESTRICT_ITEM_ID;
		boolean worldSupportsGoldSmithing = !player.getConfig().LACKS_GOLD_SMITHING && MathUtil.maxUnsigned(maxItemId, ItemId.GOLDEN_BOWL.id()) == maxItemId;
		// Failure to make a gold bowl without Legend's Quest.
		if (item.getCatalogId() == ItemId.GOLD_BAR.id() && worldSupportsGoldSmithing && player.getQuestStage(Quests.LEGENDS_QUEST) >= 0 && player.getQuestStage(Quests.LEGENDS_QUEST) <= 2) {
			player.message("You're not quite sure what to make from the gold..");
			return;
		}

		// Gold
		if (item.getCatalogId() == ItemId.GOLD_BAR.id()) {
			if (worldSupportsGoldSmithing) {
				player.message("What would you like to make?");
				handleGoldSmithing(script, player);
			} else {
				player.message("Nothing interesting happens");
			}
			return;
		}

		player.message("What would you like to make?");

		handleSmithing(script, item, player);

	}

	private void attemptDragonSquareCombine(Script script, Item item, Player player) {
		if (player.getSkills().getLevel(Skill.SMITHING.id()) < 60) {
			player.message("You need a smithing ability of at least 60 to complete this task.");
		}
		// non-kosher this message
		else if (player.getCarriedItems().getInventory().countId(ItemId.RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(), Optional.of(false)) < 1
				|| player.getCarriedItems().getInventory().countId(ItemId.LEFT_HALF_DRAGON_SQUARE_SHIELD.id(), Optional.of(false)) < 1) {
			player.message("You need the two shield halves to repair the shield.");
		} else {
			mes(script, "You set to work trying to fix the ancient shield.");
			delay(script, 2);
			mes(script, "You hammer long and hard and use all of your skill.");
			delay(script, 2);
			mes(script, "Eventually, it is ready...");
			delay(script, 2);
			mes(script, "You have repaired the Dragon Square Shield.");
			delay(script, 2);
			if (player.getCarriedItems().remove(new Item(ItemId.RIGHT_HALF_DRAGON_SQUARE_SHIELD.id()),
				new Item(ItemId.LEFT_HALF_DRAGON_SQUARE_SHIELD.id()))) {
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.DRAGON_SQUARE_SHIELD.id()));
				player.incExp(Skill.SMITHING.id(), 300, true);
			}
		}
	}

	private void handleGoldSmithing(Script script, Player player) {
		int goldOption = multi(script, player, "Golden bowl.", "Cancel");

		if (goldOption == 1) return;

		if (!config(script).MEMBER_WORLD) {
			player.message("This feature is members only");
			return;
		}

		if (!canReceive(player, new Item(ItemId.GOLDEN_BOWL.id()))) {
			player.message("Your client does not support the desired object");
			return;
		}

		/*if (player.isBusy()) {
			return;
		}*/
		if (goldOption == 0) {
			if (player.getCarriedItems().getInventory().countId(ItemId.GOLD_BAR.id(), Optional.of(false)) < 2) {
				player.message("You need two bars of gold to make this item.");
				return;
			}

			final int toMake = config(script).BATCH_PROGRESSION ?
				(player.getCarriedItems().getInventory().countId(ItemId.GOLD_BAR.id(), Optional.of(false)) / 2) : 1;
			startbatch(script, toMake);
			batchGoldSmithing(script, player);
		}
	}

	private void batchGoldSmithing(Script script, final Player player) {
		if (player.getCarriedItems().getInventory().countId(ItemId.GOLD_BAR.id(), Optional.of(false)) < 2) {
			player.message("You need two bars of gold to make this item.");
			return;
		}

		mes(script, "You hammer the metal...");
		delay(script, 3);
		if (!Formulae.breakGoldenItem(script, 50, player.getSkills().getLevel(Skill.SMITHING.id()))) {
			// The gold bars may be gone by the end of the wait, a deliberate deviation (design §2, U179).
			if (!ifheld(player, ItemId.GOLD_BAR.id(), 2)) return;
			for (int x = 0; x < 2; x++) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.GOLD_BAR.id()));
			}
			player.message("You forge a beautiful bowl made out of solid gold.");
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.GOLDEN_BOWL.id(), 1));
			player.incExp(Skill.SMITHING.id(), 120, true);
		} else {
			player.message("You make a mistake forging the bowl..");
			delay(script, 3);
			player.message("You pour molten gold all over the floor..");
			// The gold bar may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.GOLD_BAR.id())) == -1) return;
			player.incExp(Skill.SMITHING.id(), 4, true);
		}

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			delay(script);
			batchGoldSmithing(script, player);
		}
	}

	private void handleSmithing(Script script, final Item item, final Player player) {

		// First Smithing Menu
		int firstType = firstMenu(script, item, player);
		if (firstType < 0) return;

		/*if (player.isBusy()) {
			return;
		}*/

		// Second Smithing Menu
		int secondType = secondMenu(script, item, player, firstType);
		if (secondType < 0) return;

		// Distribute to the correct function to make our final choice
		int toMake = chooseItem(script, player, secondType);

		if (toMake == -1) {
			return;
		}

		final ItemSmithingDef def = player.getWorld().getServer().getEntityHandler().getSmithingDef((getBarType(item.getCatalogId()) * 24) + toMake);

		if (def == null) {
			// No definition found
			player.message("Nothing interesting happens");
			return;
		}

		int makeCount = getCount(script, def, item, player);

		if (makeCount == -1) return;

		startbatch(script, makeCount);
		batchSmithing(script, player, item, def);
	}

	private void batchSmithing(Script script, Player player, Item item, ItemSmithingDef def) {
		if (!canReceive(player, new Item(def.getItemID()))) {
			player.message("Your client does not support the desired object");
			return;
		}
		if (player.getSkills().getLevel(Skill.SMITHING.id()) < def.getRequiredLevel()) {
			player.message("You need to be at least level "
				+ def.getRequiredLevel() + " smithing to do that");
			return;
		}
		if (player.getCarriedItems().getInventory().countId(item.getCatalogId(), Optional.of(false)) < def.getRequiredBars()) {
			player.message("You need " + def.getRequiredBars() + " bars of metal to make this item");
			return;
		}
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 2
				&& player.getFatigue() >= player.MAX_FATIGUE) {
				player.message("You are too tired to smith");
				return;
			}
		}
		player.playSound("anvil");
		for (int x = 0; x < def.getRequiredBars(); x++) {
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
		}

		thinkbubble(script, item);
		boolean stackable = player.getWorld().getServer().getEntityHandler().getItemDef(def.getItemID()).isStackable();
		player.playerServerMessage(MessageType.QUEST, "You hammer the metal and make " + hammered(
			player.getWorld().getServer().getEntityHandler().getItemDef(def.getItemID()).getName(), stackable, def.getAmount()));
		if (stackable) {
			var _ = player.getCarriedItems().getInventory().add(
				new Item(def.getItemID(), def.getAmount()));
		} else {
			for (int x = 0; x < def.getAmount(); x++) {
				var _ = player.getCarriedItems().getInventory().add(new Item(def.getItemID(), 1));
			}
		}
		player.incExp(Skill.SMITHING.id(), getSmithingExp(item.getCatalogId(), def.getRequiredBars()), true);
		delay(script);

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchSmithing(script, player, item, def);
		}
	}

	private int firstMenu(Script script, Item item, Player player) {
		int option;
		ArrayList<String> options = new ArrayList<>();
		int maxItemId = player.getConfig().RESTRICT_ITEM_ID;

		// Steel Bar
		if (item.getCatalogId() == ItemId.STEEL_BAR.id()) {
			options.addAll(Arrays.asList(
				"Make Weapon",
				"Make Armour"
			));
			if (player.getConfig().CAN_FEATURE_MEMBS) {
				options.add("Make Missile Heads");
			}
			if (MathUtil.maxUnsigned(maxItemId, ItemId.NAILS.id()) == maxItemId) {
				options.add("Make Nails");
			}
			options.add("Cancel");
			String[] finalOptions = new String[options.size()];
			option = multi(script, player, options.toArray(finalOptions));

			// Cancel
			if (option == finalOptions.length - 1) return -1;

			// Missile Heads or Nails
			if (option > 1) {
				if (option == 2 && !options.contains("Make Missile Heads")) {
					// set as nails
					option = 3;
				}
			}

			return option;
		}

		// Bronze Bar
		if (item.getCatalogId() == ItemId.BRONZE_BAR.id()) {
			options.addAll(Arrays.asList(
				"Make Weapon",
				"Make Armour"
			));
			if (player.getConfig().CAN_FEATURE_MEMBS) {
				options.add("Make Missile Heads");
			}
			if (MathUtil.maxUnsigned(maxItemId, ItemId.BRONZE_WIRE.id()) == maxItemId) {
				options.add("Make Craft Item");
			}
			options.add("Cancel");
			String[] finalOptions = new String[options.size()];
			option = multi(script, player, options.toArray(finalOptions));

			// Cancel
			if (option == finalOptions.length - 1) return -1;

			// Missile Heads or Craft Item
			if (option > 1) {
				if (option == 2 && !options.contains("Make Missile Heads")) {
					// set as nails
					option = 3;
				}
			}

			return option;
		}

		// Any other bar.
		options.addAll(Arrays.asList(
			"Make Weapon",
			"Make Armour"
		));
		if (player.getConfig().CAN_FEATURE_MEMBS) {
			options.add("Make Missile Heads");
		}
		options.add("Cancel");
		String[] finalOptions = new String[options.size()];
		option = multi(script, player, options.toArray(finalOptions));

		if (option == finalOptions.length - 1) return -1;

		return option;
	}

	private int secondMenu(Script script, Item item, Player player, int firstType) {

		int offset = 0;

		ArrayList<String> options = new ArrayList<>();

		// Weapon
		if (firstType == 0) {
			player.message("Choose a type of weapon to make");
			options.add("Dagger");
			if (player.getConfig().CAN_FEATURE_MEMBS) {
				options.add("Throwing Knife");
			}
			options.addAll(Arrays.asList(
				"Sword",
				"Axe",
				"Mace"
			));
			String[] finalOptions = new String[options.size()];
			int option = multi(script, player, options.toArray(finalOptions));

			if (option > 0 && !options.contains("Throwing Knife")) {
				++option;
			}
			return option;
		}

		offset += 5;

		// Armour
		if (firstType == 1) {
			player.message("Choose a type of armour to make");
			int option = multi(script, player, "Helmet", "Shield", "Armour");
			// Cancel
			if (option < 0) return -1;

			return offset + option;
		}

		offset += 3;

		if (firstType == 2) {
			if (!config(script).MEMBER_WORLD) {
				player.message("This feature is members only");
				return -1;
			}

			int option;

			// During or after Tourist Trap
			if (player.getQuestStage(Quests.TOURIST_TRAP) >= 8
				|| player.getQuestStage(Quests.TOURIST_TRAP) == -1) {
				option = multi(script, player, "Make Arrow Heads.", "Forge Dart Tips.", "Cancel.");

				// Cancel
				if (option == 2) return -1;
			}

			// Before Tourist Trap
			else {
				option = multi(script, player, "Make Arrow Heads.", "Cancel.");

				// Cancel
				if (option == 2) return -1;
			}

			// Cancel
			if (option < 0) return -1;

			return offset + option;
		}

		if (firstType == 3) {

			// Nails
			if (item.getCatalogId() == ItemId.STEEL_BAR.id()) {
				makeNails(script, item, player);
			}

			// Bronze Wire
			else if (item.getCatalogId() == ItemId.BRONZE_BAR.id()) {
				makeWire(script, item, player);
			}
		}

		return -1;
	}

	private void makeNails(Script script, Item item, Player player) {
		if (!canReceive(player, new Item(ItemId.NAILS.id()))) {
			player.message("Your client does not support the desired object");
			return;
		}

		if (player.getSkills().getLevel(Skill.SMITHING.id()) < 34) {
			player.message("You need to be at least level 34 smithing to do that");
			return;
		}
		if (player.getCarriedItems().getInventory().countId(ItemId.STEEL_BAR.id(), Optional.of(false)) < 1) {
			player.playerServerMessage(MessageType.QUEST, "You need 1 bar of metal to make this item");
			return;
		}
		thinkbubble(script, item);
		var _ = player.getCarriedItems().remove(new Item(ItemId.STEEL_BAR.id()));
		player.playerServerMessage(MessageType.QUEST, "You hammer the metal and make some nails");
		var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.NAILS.id(), 2));
		player.incExp(Skill.SMITHING.id(), 150, true);
	}

	private void makeWire(Script script, Item item, Player player) {
		player.message("What sort of craft item do you want to make?");
		int bronzeWireOption = multi(script, player, "Bronze Wire(1 bar)", "Cancel");

		if (bronzeWireOption == 1) return;

		if (!config(script).MEMBER_WORLD) {
			player.message("This feature is members only");
			return;
		}

		if (!canReceive(player, new Item(ItemId.BRONZE_WIRE.id()))) {
			player.message("Your client does not support the desired object");
			return;
		}

		/*if (player.isBusy()) {
			return;
		}*/
		if (player.getSkills().getLevel(Skill.SMITHING.id()) < 4) {
			player.message("You need to be at least level 4 smithing to do that");
			return;
		}
		if (player.getCarriedItems().getInventory().countId(ItemId.BRONZE_BAR.id(), Optional.of(false)) < 1) {
			player.playerServerMessage(MessageType.QUEST, "You need 1 bar of metal to make this item");
			return;
		}
		if (bronzeWireOption == 0) {
			thinkbubble(script, item);
			var _ = player.getCarriedItems().remove(new Item(ItemId.BRONZE_BAR.id()));
			player.playerServerMessage(MessageType.QUEST, "You hammer the Bronze Bar and make some bronze wire");
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BRONZE_WIRE.id(), 1));
			player.incExp(Skill.SMITHING.id(), 50, true);
		}
	}

	private int chooseItem(Script script, Player player, int secondType) {
		// Dagger
		if (secondType == 0) return 0;

			// Throwing Knife
		else if (secondType == 1) {
			if (!config(script).MEMBER_WORLD) {
				player.message("This feature is members only");
				return -1;
			}
			return 1;
		}

		// Sword
		else if (secondType == 2) return swordChoice(script, player);

			// Axe
		else if (secondType == 3) return axeChoice(script, player);

			// Mace
		else if (secondType == 4) return 9;

			// Helmet
		else if (secondType == 5) return helmetChoice(script, player);

			// Shield
		else if (secondType == 6) return shieldChoice(script, player);

			// Armour
		else if (secondType == 7) return armourChoice(script, player);

			// Arrowheads
		else if (secondType == 8) return 18;

		// Dart tips
		else if (secondType == 9) {
			if (player.getQuestStage(Quests.TOURIST_TRAP) >= 8 || player.getQuestStage(Quests.TOURIST_TRAP) == -1) {
				return 20;
			}
		}

		return -1;
	}

	private int swordChoice(Script script, Player player) {
		player.message("What sort of sword do you want to make?");
		int option = multi(script, player, "Short sword",
			"Long sword (2 bars)", "Scimitar (2 bars)",
			"2-handed sword (3 bars)");
		if (option == 0) return 2; // Short Sword
		else if (option == 1) return 3; // Long Sword
		else if (option == 2) return 4; // Scimitar
		else if (option == 3) return 5; // 2-handed Sword
		return -1;
	}

	private int axeChoice(Script script, Player player) {
		player.message("What sort of axe do you want to make?");
		int option = multi(script, player, "Hatchet", "Battle Axe (3 bars)");
		if (option == 0) return 6; // Hatchet
		else if (option == 1) return 8; // Battle Axe
		return -1;
	}

	private int helmetChoice(Script script, Player player) {
		player.message("What sort of helmet do you want to make?");
		int option = multi(script, player, "Medium Helmet",
			"Large Helmet (2 bars)");
		if (option == 0) return 10; // Medium Helmet
		else if (option == 1) return 11; // Large Helmet
		return -1;
	}

	private int shieldChoice(Script script, Player player) {
		player.message("What sort of shield do you want to make?");
		int option = multi(script, player, "Square Shield (2 bars)",
			"Kite Shield (3 bars)");
		if (option == 0) return 12; // Square Shield
		else if (option == 1) return 13; // Kite Shield
		return -1;
	}

	private int armourChoice(Script script, Player player) {
		player.message("What sort of armour do you want to make?");
		final boolean chainLegs = config(script).WANT_CHAIN_LEGS;
		ArrayList<String> options = new ArrayList<>();
		if (chainLegs) {
			options.add("Chain mail legs (2 bars)");
		}
		options.add("Chain mail body (3 bars)");
		options.add("Plate mail body (5 bars)");
		options.add("Plate mail legs (3 bars)");
		options.add("Plated Skirt (3 bars)");
		if (config(script).WANT_CUSTOM_SPRITES) {
			options.add("Chain mail top (3 bars)");
			options.add("Plate mail top (5 bars)");
		}

		String[] finalOptions = new String[options.size()];

		int option = multi(script, player, options.toArray(finalOptions));

		if (chainLegs && option >=0) {
			if (option == 0) return 21; // Chain Mail Legs
			else option -= 1;
		}

		if (option == 0) return 14; // Chain Mail Body
		else if (option == 1) return 15; // Plate Mail Body
		else if (option == 2) return 16; // Plate Mail Legs
		else if (option == 3) return 17; // Plated Skirt
		else if (config(script).WANT_CUSTOM_SPRITES) {
			if (option == 4) {
				return 22; // Chain mail top
			} else if (option == 5) {
				return 23; // Plate mail top
			}
		}
		return -1;
	}

	private int getCount(Script script, ItemSmithingDef def, Item item, Player player) {
		int count = 1;
		if (config(script).BATCH_PROGRESSION) {
			String[] options = {
				"Make 1",
				"Make 5",
				"Make 10",
				"Make All"
			};

			count = multi(script, player, options);

			if (count == -1) {
				return -1;
			}

			int maximumMakeCount = player.getCarriedItems().getInventory().countId(item.getCatalogId(), Optional.of(false)) / def.getRequiredBars();

			return count != 3
				? Integer.parseInt(options[count].replaceAll("Make ", ""))
				: maximumMakeCount;
		}

		return count;
	}

	/**
	 * Gets the smithing exp for the given amount of the right bars
	 */
	public int getSmithingExp(int barID, int barCount) {
		int[] exps = {50, 100, 150, 200, 250, 300};
		int type = getBarType(barID);
		if (type < 0) {
			return 0;
		}
		return (exps[type] * barCount);
	}

	/**
	 * Gets the min level required to smith a bar
	 */
	public int minSmithingLevel(int barID) {
		int[] levels = {1, 15, 30, 50, 70, 85};
		int type = getBarType(barID);
		if (type < 0) {
			return -1;
		}
		return levels[type];
	}

	/**
	 * Gets the type of bar we have
	 */
	public int getBarType(int barID) {
		switch (ItemId.getById(barID)) {
			case BRONZE_BAR:
				return 0;
			case IRON_BAR:
				return 1;
			case STEEL_BAR:
				return 2;
			case GOLD_BAR:
			case MITHRIL_BAR:
				return 3;
			case ADAMANTITE_BAR:
				return 4;
			case RUNITE_BAR:
				return 5;
			default:
				break;
		}
		return -1;
	}

	/**
	 * What the anvil's line says was made, a deliberate deviation (design §2, U226): Jagex's words, as the recordings show,
	 * never naming the metal ("a kite shield", "an axe", "10 arrow heads"), with "some throwing knives." and the dart
	 * tips' full stop; upstream's is "a " or the amount, then the item's whole name lowercased (Smithing.java:325-331).
	 */
	static String hammered(String name, boolean stackable, int amount) {
		String made = name.toLowerCase().replaceFirst("\\b(bronze|iron|steel|mithril|adamantite|rune) ", "");
		if (made.equals("throwing knife")) {
			return "some throwing knives.";
		}
		if (stackable) {
			return amount + " " + made + (made.equals("dart tips") ? "." : "");
		}
		return ("aeiou".indexOf(made.charAt(0)) >= 0 ? "an " : "a ") + made;
	}
}
