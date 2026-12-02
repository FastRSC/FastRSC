package fastrsc.content.plugins.authentic.skills.firemaking;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.SkillCapes;
import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.external.FiremakingDef;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.region.TileValue;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.plugins.triggers.UseObjTrigger;
import fastrsc.content.api.util.rsc.CollisionFlag;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Firemaking implements UseObjTrigger, UseInvTrigger {

	private final static int TINDERBOX = ItemId.TINDERBOX.id();
	/**
	 * LOG IDs
	 **/
	private static int[] LOGS = {ItemId.LOGS.id(), ItemId.OAK_LOGS.id(), ItemId.WILLOW_LOGS.id(),
			ItemId.MAPLE_LOGS.id(), ItemId.YEW_LOGS.id(), ItemId.MAGIC_LOGS.id()};

	@Override
	public boolean blockUseObj(Player player, GroundItem item, Item myItem) {
		return myItem.getCatalogId() == TINDERBOX && inArray(item.getID(), LOGS);
	}

	@Override
	public void onUseObj(Script script, Player player, GroundItem item, Item myItem) {
		if (config(script).CUSTOM_FIREMAKING) {
			switch (ItemId.getById(item.getID())) {
				case LOGS:
				case OAK_LOGS:
				case WILLOW_LOGS:
				case MAPLE_LOGS:
				case YEW_LOGS:
				case MAGIC_LOGS:
					handleCustomFiremaking(script, item, player);
					break;
				default:
					player.message("Nothing interesting happens");
			}
		} else {
			if (item.getID() == ItemId.LOGS.id()) {
				handleFiremaking(script, item, player);
			} else
				player.message("Nothing interesting happens");
		}
	}

	private void handleFiremaking(Script script, final GroundItem gItem, Player player) {
		final FiremakingDef def = player.getWorld().getServer().getEntityHandler().getFiremakingDef(gItem.getID());
		if (def == null) {
			player.message("Nothing interesting happens.");
			return;
		}

		if (player.getViewArea().getGameObject(gItem.getLocation()) != null) {
			player.playerServerMessage(MessageType.QUEST, "You can't light a fire here");
			return;
		}

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = Formulae.getRepeatTimes(player, Skill.FIREMAKING.id());
		}

		startbatch(script, repeat);
		batchFiremaking(script, player, gItem, def);

	}

	private void batchFiremaking(Script script, Player player, GroundItem gItem, FiremakingDef def) {
		thinkbubble(script, new Item(TINDERBOX));
		player.playerServerMessage(MessageType.QUEST, "You attempt to light the logs");
		delay(script, 3);
		if (Formulae.lightLogs(script, player.getSkills().getLevel(Skill.FIREMAKING.id()))) {
			if (!gItem.isRemoved()) {
				player.playerServerMessage(MessageType.QUEST, "The fire catches and the logs begin to burn");

				// Remove logs and add fire scenery.
				final int duration = SkillCapes.shouldActivate(player, ItemId.FIREMAKING_CAPE) ? def.getLength() * 2 : def.getLength();
				player.getWorld().unregisterItem(gItem);
				final GameObject fire = new GameObject(player.getWorld(), gItem.getLocation(), 97, 0, 0);
				player.getWorld().registerGameObject(fire);
				player.getWorld().getServer().getGameEventHandler().add(
					new SingleEvent(player.getWorld(), null, duration, "Light Logs Fire Removal") {
						@Override
						public void action() {
							getWorld().registerItem(new GroundItem(
								getWorld(),
								ItemId.ASHES.id(),
								fire.getX(),
								fire.getY(),
								1, (Player) null));
							getWorld().unregisterGameObject(fire);
						}
					}
				);
				player.incExp(Skill.FIREMAKING.id(), getExp(player.getSkills().getMaxStat(Skill.FIREMAKING.id()), 25), true);
			}

			if (config(script).BATCH_PROGRESSION) {
				firemakingWalk(player);
				delay(script, 2);
			}

			// Repeat on success
			updatebatchlocation(script, player.getLocation());
			updatebatch(script);
			if (!ifinterrupted(script) && !isbatchcomplete(script)) {

				// Drop new log
				Item log = player.getCarriedItems().getInventory().get(
					player.getCarriedItems().getInventory().getLastIndexById(gItem.getID(), Optional.of(false))
				);
				if (log == null) return;
				var _ = player.getCarriedItems().remove(log);
				gItem = new GroundItem(player.getWorld(), log.getCatalogId(), player.getX(), player.getY(),1, player);
				player.getWorld().registerItem(gItem);
				if (player.getViewArea().getGameObject(gItem.getLocation()) != null) {
					player.playerServerMessage(MessageType.QUEST, "You can't light a fire here");
					return;
				}
				batchFiremaking(script, player, gItem, def);
			}
		} else {
			player.playerServerMessage(MessageType.QUEST, "You fail to light a fire");

			// Repeat on fail
			updatebatchlocation(script, player.getLocation());
			updatebatch(script);
			if (!ifinterrupted(script) && !isbatchcomplete(script)) {
				delay(script, 2);
				batchFiremaking(script, player, gItem, def);
			}
		}
	}

	private void handleCustomFiremaking(Script script, final GroundItem gItem, Player player) {
		final FiremakingDef def = player.getWorld().getServer().getEntityHandler().getFiremakingDef(gItem.getID());

		if (def == null) {
			player.message("Nothing interesting happens");
			return;
		}

		if (player.getSkills().getLevel(Skill.FIREMAKING.id()) < def.getRequiredLevel()) {
			player.message("You need at least " + def.getRequiredLevel() + " firemaking to light these logs");
			return;
		}

		if (player.getViewArea().getGameObject(gItem.getLocation()) != null) {
			player.playerServerMessage(MessageType.QUEST, "You can't light a fire here");
			return;
		}

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = Formulae.getRepeatTimes(player, Skill.FIREMAKING.id());
		}

		startbatch(script, repeat);
		batchCustomFiremaking(script, player, gItem, def);
	}

	private void batchCustomFiremaking(Script script, Player player, GroundItem gItem, FiremakingDef def) {
		thinkbubble(script, new Item(TINDERBOX));
		player.playerServerMessage(MessageType.QUEST, "You attempt to light the logs");
		delay(script, 3);
		if (Formulae.lightCustomLogs(script, def, player.getSkills().getLevel(Skill.FIREMAKING.id()))) {
			if (!gItem.isRemoved()) {
				player.playerServerMessage(MessageType.QUEST, "The fire catches and the logs begin to burn");
				player.getWorld().unregisterItem(gItem);

				final GameObject fire = new GameObject(player.getWorld(), gItem.getLocation(), 97, 0, 0);
				player.getWorld().registerGameObject(fire);

				final int duration = SkillCapes.shouldActivate(player, ItemId.FIREMAKING_CAPE) ? (330 * 1000) : def.getLength();
				player.getWorld().getServer().getGameEventHandler().add(
					new SingleEvent(player.getWorld(), null, duration, "Firemaking Logs Lit") {
						@Override
						public void action() {
							if (fire != null) {
								getWorld().registerItem(new GroundItem(
									player.getWorld(),
									ItemId.ASHES.id(),
									fire.getX(),
									fire.getY(),
									1, (Player) null));
								getWorld().unregisterGameObject(fire);
							}
						}
					});

				player.incExp(Skill.FIREMAKING.id(), def.getExp(), true);
				if (config(script).BATCH_PROGRESSION) {
					firemakingWalk(player);
				}
			}

			// Repeat if success
			updatebatchlocation(script, player.getLocation());
			updatebatch(script);
			if (!ifinterrupted(script) && !isbatchcomplete(script)) {
				// Drop new log
				Item log = player.getCarriedItems().getInventory().get(
					player.getCarriedItems().getInventory().getLastIndexById(gItem.getID(), Optional.of(false))
				);
				if (log == null) return;
				delay(script);
				// The log may be gone by the end of the wait, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(log) == -1) return;
				gItem = new GroundItem(player.getWorld(), log.getCatalogId(), player.getX(), player.getY(),1, player);
				player.getWorld().registerItem(gItem);
				delay(script, 2);
				if (player.getViewArea().getGameObject(gItem.getLocation()) != null) {
					player.playerServerMessage(MessageType.QUEST, "You can't light a fire here");
					return;
				}
				batchCustomFiremaking(script, player, gItem, def);
			}
		} else {
			player.playerServerMessage(MessageType.QUEST, "You fail to light a fire");

			updatebatchlocation(script, player.getLocation());
			updatebatch(script);
			if (!ifinterrupted(script) && !isbatchcomplete(script)) {
				delay(script, 2);
				batchCustomFiremaking(script, player, gItem, def);
			}
		}
	}

	private void firemakingWalk(Player player) {
		int xPos = player.getX();
		int yPos = player.getY();
		TileValue tile = player.getWorld().getTile(xPos, yPos);
		TileValue tileNear;

		if ((tile.traversalMask & CollisionFlag.WEST_BLOCKED) == 0) {
			tileNear = player.getWorld().getTile(xPos + 1, yPos);
			if (tileNear != null && (tileNear.traversalMask & CollisionFlag.FULL_BLOCK) == 0
				&& player.getViewArea().getGameObject(new Point(xPos + 1, yPos)) == null) {
				player.walk(player.getX() + 1, player.getY());
				return;
			}
		} if ((tile.traversalMask & CollisionFlag.EAST_BLOCKED) == 0) {
			tileNear = player.getWorld().getTile(xPos - 1, yPos);
			if (tileNear != null && (tileNear.traversalMask & CollisionFlag.FULL_BLOCK) == 0
				&& player.getViewArea().getGameObject(new Point(xPos - 1, yPos)) == null) {
				player.walk(player.getX() - 1, player.getY());
				return;
			}
		} if ((tile.traversalMask & CollisionFlag.NORTH_BLOCKED) == 0) {
			tileNear = player.getWorld().getTile(xPos, yPos - 1);
			if (tileNear != null && (tileNear.traversalMask & CollisionFlag.FULL_BLOCK) == 0
				&& player.getViewArea().getGameObject(new Point(xPos, yPos - 1)) == null) {
				player.walk(player.getX(), player.getY() - 1);
				return;
			}
		} if ((tile.traversalMask & CollisionFlag.SOUTH_BLOCKED) == 0) {
			tileNear = player.getWorld().getTile(xPos, yPos + 1);
			if (tileNear != null && (tileNear.traversalMask & CollisionFlag.FULL_BLOCK) == 0
				&& player.getViewArea().getGameObject(new Point(xPos, yPos + 1)) == null) {
				player.walk(player.getX(), player.getY() + 1);
				return;
			}
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return compareItemsIds(item1, item2, TINDERBOX, ItemId.LOGS.id()) || (player.getConfig().CUSTOM_FIREMAKING &&
		(item1.getCatalogId() == TINDERBOX && inArray(item2.getCatalogId(), LOGS) || item2.getCatalogId() == TINDERBOX && inArray(item1.getCatalogId(), LOGS)));
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (item1.getCatalogId() == TINDERBOX && inArray(item2.getCatalogId(), LOGS) || item2.getCatalogId() == TINDERBOX && inArray(item1.getCatalogId(), LOGS)) {
			player.playerServerMessage(MessageType.QUEST, "I think you should put the logs down before you light them!");
		}
	}

	public static int getExp(int level, int baseExp) {
		return (int) ((baseExp + (level * 1.75)) * 4);
	}
}
