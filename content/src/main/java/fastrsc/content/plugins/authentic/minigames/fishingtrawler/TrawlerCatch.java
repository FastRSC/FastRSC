package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.Formulae;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class TrawlerCatch implements OpLocTrigger {

	private static final int TRAWLER_CATCH = 1106;
	private static final int[] JUNK_ITEMS = new int[]{
		ItemId.OLD_BOOT.id(),
		ItemId.DAMAGED_ARMOUR_1.id(),
		ItemId.DAMAGED_ARMOUR_2.id(),
		ItemId.RUSTY_SWORD.id(),
		ItemId.BROKEN_ARROW.id(),
		ItemId.BUTTONS.id(),
		ItemId.BROKEN_STAFF.id(),
		ItemId.VASE.id(),
		ItemId.CERAMIC_REMAINS.id(),
		ItemId.BROKEN_GLASS_DIGSITE_LVL_2.id(), // Broken glass
		ItemId.EDIBLE_SEAWEED.id(),
		ItemId.OYSTER.id()
	};

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == TRAWLER_CATCH;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == TRAWLER_CATCH) {
			mes(script, "you search the smelly net");
			delay(script, 3);
			thinkbubble(script, new Item(ItemId.NET.id()));
			if (player.getCache().hasKey("fishing_trawler_reward")) {
				player.message("you find...");
				int fishCaught = player.getCache().getInt("fishing_trawler_reward");

				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.FISHING_CAPE.id())) {
					fishCaught *= 1.5;
				}

				boolean isFishRoll;
				for (int fishGiven = 0; fishGiven < fishCaught; fishGiven++) {
					isFishRoll = DataConversions.random(script, 0, 1) == 1;
					// roll for a fish
					if (isFishRoll) {
						if (catchFish(script, 81, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..a manta ray!");
							delay(script, 2);
							give(player, ItemId.RAW_MANTA_RAY.id(), 1);
							player.incExp(Skill.FISHING.id(), 460, false);
						} else if (catchFish(script, 79, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..a sea turtle!");
							delay(script, 2);
							give(player, ItemId.RAW_SEA_TURTLE.id(), 1);
							player.incExp(Skill.FISHING.id(), 380, false);
						} else if (catchFish(script, 76, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..a shark!");
							delay(script, 2);
							give(player, ItemId.RAW_SHARK.id(), 1);
							player.incExp(Skill.FISHING.id(), 440, false);
						} else if (catchFish(script, 50, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..a sword fish");
							delay(script, 2);
							give(player, ItemId.RAW_SWORDFISH.id(), 1);
							player.incExp(Skill.FISHING.id(), 400, false);
						} else if (catchFish(script, 40, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..a lobster");
							delay(script, 2);
							give(player, ItemId.RAW_LOBSTER.id(), 1);
							player.incExp(Skill.FISHING.id(), 360, false);
						} else if (catchFish(script, 30, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..some tuna");
							delay(script, 2);
							give(player, ItemId.RAW_TUNA.id(), 1);
							player.incExp(Skill.FISHING.id(), 320, false);
						} else if (catchFish(script, 15, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..some anchovies");
							delay(script, 2);
							give(player, ItemId.RAW_ANCHOVIES.id(), 1);
							player.incExp(Skill.FISHING.id(), 160, false);
						} else if (catchFish(script, 5, player.getSkills().getLevel(Skill.FISHING.id()))) {
							mes(script, "..a sardine");
							delay(script, 2);
							give(player, ItemId.RAW_SARDINE.id(), 1);
							player.incExp(Skill.FISHING.id(), 80, false);
						} else {
							mes(script, "..some shrimp");
							delay(script, 2);
							give(player, ItemId.RAW_SHRIMP.id(), 1);
							player.incExp(Skill.FISHING.id(), 40, false);
						}
					} else {
						int randomJunkItem = JUNK_ITEMS[DataConversions.random(script, 0, JUNK_ITEMS.length - 1)];
						if (randomJunkItem == ItemId.EDIBLE_SEAWEED.id()) { // Edible seaweed
							mes(script, "..some seaweed");
							delay(script, 2);
							give(player, ItemId.EDIBLE_SEAWEED.id(), 1);
							player.incExp(Skill.FISHING.id(), 20, false);
						} else if (randomJunkItem == ItemId.OYSTER.id()) { // Oyster
							mes(script, "..an oyster!");
							delay(script, 2);
							give(player, ItemId.OYSTER.id(), 1);
							player.incExp(Skill.FISHING.id(), 40, false);
						} else {
							// Broken glass, buttons, damaged armour, ceramic remains
							if (randomJunkItem == ItemId.BROKEN_GLASS_DIGSITE_LVL_2.id() || randomJunkItem == ItemId.BUTTONS.id()
								|| randomJunkItem == ItemId.DAMAGED_ARMOUR_1.id() || randomJunkItem == ItemId.DAMAGED_ARMOUR_2.id()
								|| randomJunkItem == ItemId.CERAMIC_REMAINS.id()) {
								mes(script, "..some " + player.getWorld().getServer().getEntityHandler().getItemDef(randomJunkItem).getName());
								delay(script, 2);
							}
							// Old boot
							else if (randomJunkItem == ItemId.OLD_BOOT.id()) {
								mes(script, "..an " + player.getWorld().getServer().getEntityHandler().getItemDef(randomJunkItem).getName());
								delay(script, 2);
							}
							// broken arrow, broken staff, Rusty sword, vase
							else {
								mes(script, "..a " + player.getWorld().getServer().getEntityHandler().getItemDef(randomJunkItem).getName());
								delay(script, 2);
							}
							give(player, randomJunkItem, 1);
							player.incExp(Skill.FISHING.id(), 5, false);
						}
					}
					player.getCache().set("fishing_trawler_reward", fishCaught - (fishGiven + 1));
				}
				player.getCache().remove("fishing_trawler_reward");
				player.message("that's the lot");
			} else {
				player.message("the smelly net is empty");
			}
		}
	}

	private boolean catchFish(Script script, int levelReq, int level) {
		return Formulae.calcGatheringSuccessfulLegacy(script, levelReq, level, 18);
	}

}
