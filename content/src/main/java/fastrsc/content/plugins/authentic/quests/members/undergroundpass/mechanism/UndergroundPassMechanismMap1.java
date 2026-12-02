package fastrsc.content.plugins.authentic.quests.members.undergroundpass.mechanism;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassMechanismMap1 implements UseInvTrigger, UseLocTrigger {

	/**
	 * OBJECT IDs
	 **/
	private static int OLD_BRIDGE = 726;
	private static int STALACTITE_1 = 771;
	private static int STALACTITE_2 = 798;
	private static int SWAMP_CROSS = 754;


	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		String itemArrow1 = item1.getDef(player.getWorld()).getName().toLowerCase();
		String itemArrow2 = item2.getDef(player.getWorld()).getName().toLowerCase();
		return (item1.getCatalogId() == ItemId.DAMP_CLOTH.id() && itemArrow2.contains("arrows"))
				|| (itemArrow1.contains("arrows") && item2.getCatalogId() == ItemId.DAMP_CLOTH.id());
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		String itemArrow1 = item1.getDef(player.getWorld()).getName().toLowerCase();
		String itemArrow2 = item2.getDef(player.getWorld()).getName().toLowerCase();
		if ((item1.getCatalogId() == ItemId.DAMP_CLOTH.id() && itemArrow2.contains("arrows"))
				|| (itemArrow1.contains("arrows") && item2.getCatalogId() == ItemId.DAMP_CLOTH.id())) {
			int idArrow = itemArrow2.contains("arrows") ? item2.getCatalogId() : item1.getCatalogId();
			player.message("you wrap the damp cloth around the arrow head");
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(ItemId.DAMP_CLOTH.id()));
			var _ = player.getCarriedItems().remove(new Item(idArrow));
			give(player, ItemId.ARROW.id(), 1);
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return (item.getCatalogId() == ItemId.ARROW.id() && obj.getID() == 97)
				|| (item.getCatalogId() == ItemId.LIT_ARROW.id() && obj.getID() == OLD_BRIDGE)
				|| (item.getCatalogId() == ItemId.ROPE.id() && (obj.getID() == STALACTITE_1 || obj.getID() == STALACTITE_2 || obj.getID() == STALACTITE_2 + 1))
				|| (item.getCatalogId() == ItemId.ROCKS.id() && (obj.getID() == SWAMP_CROSS || obj.getID() == 795));
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (item.getCatalogId() == ItemId.ARROW.id() && obj.getID() == 97) {
			player.message("you light the cloth wrapped arrow head");
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(ItemId.ARROW.id()));
			give(player, ItemId.LIT_ARROW.id(), 1);
		}
		else if (item.getCatalogId() == ItemId.LIT_ARROW.id() && obj.getID() == OLD_BRIDGE) {
			if (hasABow(player)) {
				// The trigger's item is still carried at the plugin's first run (design §2, U178).
				var _ = player.getCarriedItems().remove(new Item(ItemId.LIT_ARROW.id()));
				if ((getCurrentLevel(player, Skill.RANGED.id()) < 25) || (player.getY() != 3417 && player.getX() < 701)) {
					mes(script, "you fire the lit arrow at the bridge");
					delay(script, 3);
					mes(script, "it burns out and has little effect");
					delay(script, 3);
				} else {
					mes(script, "you fire your arrow at the rope supporting the bridge");
					delay(script, 3);
					if (DataConversions.getRandom(script).nextInt(5) == 1) {
						player.message("the arrow just misses the rope");
					} else {
						if (player.getQuestStage(Quests.UNDERGROUND_PASS) == 2) {
							player.updateQuestStage(Quests.UNDERGROUND_PASS, 3);
						}
						mes(script, "the arrow impales the wooden bridge, just below the rope support");
						delay(script, 3);
						mes(script, "the rope catches alight and begins to burn");
						delay(script, 3);
						mes(script, "the bridge swings down creating a walkway");
						delay(script, 3);
						player.getWorld().replaceGameObject(obj,
							new GameObject(obj.getWorld(), obj.getLocation(), 727, obj.getDirection(), obj
								.getType()));
						player.getWorld().delayedSpawnObject(obj.getLoc(), (int) config(script).scaledGameMs(10000));
						player.teleport(702, 3420);
						delay(script, 2);
						player.teleport(706, 3420);
						delay(script);
						player.teleport(709, 3420);
						player.message("you rush across the bridge");
					}
				}
			} else {
				player.message("first you'll need a bow");
			}
		}
		else if (item.getCatalogId() == ItemId.ROPE.id() && (obj.getID() == STALACTITE_1 || obj.getID() == STALACTITE_2 || obj.getID() == STALACTITE_2 + 1)) {
			mes(script, "you lasso the rope around the stalactite");
			delay(script, 3);
			mes(script, "and pull yourself up");
			delay(script, 3);
			if (obj.getID() == STALACTITE_1) {
				player.teleport(695, 3435);
			} else if (obj.getID() == STALACTITE_2) {
				player.teleport(677, 3435);
			} else if (obj.getID() == STALACTITE_2 + 1) {
				player.teleport(682, 3436);
			}
			player.message("you climb from stalactite to stalactite and over the rocks");
		}
		else if (item.getCatalogId() == ItemId.ROCKS.id() && obj.getID() == SWAMP_CROSS) {
			mes(script, "you throw the rocks onto the swamp");
			delay(script, 3);
			player.message("and carefully tread from one to another");
			// The rocks may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.ROCKS.id())) == -1) return;
			GameObject object = new GameObject(player.getWorld(), Point.location(697, 3441), 774, 2, 0);
			player.getWorld().registerGameObject(object);
			player.getWorld().delayedRemoveObject(object, (int) config(script).scaledGameMs(10000));
			if (player.getX() <= 695) {
				player.teleport(698, 3441);
				delay(script, 2);
				player.teleport(700, 3441);
			} else {
				player.teleport(698, 3441);
				delay(script, 2);
				player.teleport(695, 3441);
			}
		}
		else if (item.getCatalogId() == ItemId.ROCKS.id() && obj.getID() == 795) {
			mes(script, "you throw the rocks onto the swamp");
			delay(script, 3);
			player.message("and carefully tread from one to another");
			// The rocks may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.ROCKS.id())) == -1) return;
			GameObject object = new GameObject(player.getWorld(), Point.location(714, 3418), 774, 0, 0);
			player.getWorld().registerGameObject(object);
			player.getWorld().delayedRemoveObject(object, (int) config(script).scaledGameMs(10000));
			if (player.getY() >= 3418) {
				player.teleport(715, 3416);
			} else {
				player.teleport(713, 3420);
			}
		}
	}

	private boolean hasABow(Player player) {
		synchronized(player.getCarriedItems().getInventory().getItems()) {
			for (Item bow : player.getCarriedItems().getInventory().getItems()) {
				String bowName = bow.getDef(player.getWorld()).getName().toLowerCase();
				if (bowName.contains("bow")) {
					return true;
				}
			}
			return false;
		}
	}
}
