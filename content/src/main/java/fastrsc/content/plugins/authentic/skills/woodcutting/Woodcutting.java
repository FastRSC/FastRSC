package fastrsc.content.plugins.authentic.skills.woodcutting;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.EnchantedCrowns;
import fastrsc.content.api.content.SkillCapes;
import fastrsc.content.api.external.ObjectWoodcuttingDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Woodcutting implements OpLocTrigger, UseLocTrigger {

	@Override
	public boolean blockOpLoc(final Player player, final GameObject obj,
							  final String command) {
		final ObjectWoodcuttingDef def = player.getWorld().getServer().getEntityHandler().getObjectWoodcuttingDef(obj.getID());
		return (command.equals("chop") && def != null && obj.getID() != 245);
	}

	private void handleWoodcutting(Script script, final GameObject object, final Player player,
								   final int click) {
		final ObjectWoodcuttingDef def = player.getWorld().getServer().getEntityHandler().getObjectWoodcuttingDef(object.getID());
		/*if (player.isBusy()) {
			return;
		}*/
		if (!player.withinRange(object, 2)) {
			return;
		}
		if (def == null) { // This shouldn't happen
			player.message("Nothing interesting happens");
			return;
		}
		if (def.getReqLevel() > 1 && !config(script).MEMBER_WORLD) {
			player.message(player.MEMBER_MESSAGE);
			return;
		}
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 1
				&& player.getFatigue() >= player.MAX_FATIGUE) {
				player.playerServerMessage(MessageType.QUEST, "You are too tired to cut the tree");
				return;
			}
		}
		if (player.getSkills().getLevel(Skill.WOODCUTTING.id()) < def.getReqLevel()) {
			player.message("You need a woodcutting level of " + def.getReqLevel() + " to axe this tree");
			return;
		}

		// determine axe, highest tier axes are authentically searched for first
		int axeId = -1;
		for (final int a : Formulae.woodcuttingAxeIDs) {
			if (player.getCarriedItems().hasCatalogID(a, Optional.of(false))) {
				axeId = a;
				break;
			}
		}
		if (axeId < 0) {
			player.playerServerMessage(MessageType.QUEST, "You need an axe to chop this tree down");
			return;
		}

		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = Formulae.getRepeatTimes(player, Skill.WOODCUTTING.id());
		}

		startbatch(script, repeat);
		batchWoodcutting(script, player, object, def, axeId);
	}

	private void batchWoodcutting(Script script, Player player, GameObject object, ObjectWoodcuttingDef def, int axeId) {
		player.playerServerMessage(MessageType.QUEST, "You swing your " + player.getWorld().getServer().getEntityHandler().getItemDef(axeId).getName().toLowerCase() + " at the tree...");
		thinkbubble(script, new Item(axeId));
		delay(script, 3);

		final Item log = new Item(def.getLogId());
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 1
				&& player.getFatigue() >= player.MAX_FATIGUE) {
				player.playerServerMessage(MessageType.QUEST, "You are too tired to cut the tree");
				return;
			}
		}
		if (player.getSkills().getLevel(Skill.WOODCUTTING.id()) < def.getReqLevel()) {
			player.message("You need a woodcutting level of " + def.getReqLevel() + " to axe this tree");
			return;
		}

		// New trees update; map32 introduced new trees & made woodcut xp no longer be scaled
		boolean isOldWoodcut = (player.getConfig().SCALED_WOODCUT_XP || player.getConfig().BASED_MAP_DATA < 32) && def.getLogId() == ItemId.LOGS.id();
		if ((!isOldWoodcut && getLog(script, def, player.getSkills().getLevel(Skill.WOODCUTTING.id()), axeId))
			|| (isOldWoodcut && Formulae.chopLogs(script, player.getSkills().getLevel(Skill.WOODCUTTING.id())))) {
			//check if the tree is still up
			GameObject obj = player.getViewArea().getGameObject(object.getID(), object.getX(), object.getY());
			if (!player.getConfig().SHARED_GATHERING_RESOURCES || obj != null) {
				var _ = player.getCarriedItems().getInventory().add(log);
				player.playerServerMessage(MessageType.QUEST, "You get some wood");
				if (isOldWoodcut) {
					player.incExp(Skill.WOODCUTTING.id(), getExpRetro(player.getSkills().getMaxStat(Skill.WOODCUTTING.id()), 25), true);
				} else {
					player.incExp(Skill.WOODCUTTING.id(), def.getExp(), true);
				}

				if (EnchantedCrowns.shouldActivate(player, ItemId.CROWN_OF_THE_ITEMS)) {
					player.playerServerMessage(MessageType.QUEST, "Your crown shines and an extra item appears on the ground");
					player.getWorld().registerItem(
						new GroundItem(player.getWorld(), log.getCatalogId(), player.getX(), player.getY(), 1, player), player.getConfig().GAME_TICK * 50);
					EnchantedCrowns.useCharge(player, ItemId.CROWN_OF_THE_ITEMS);
				}
			} else {
				player.playerServerMessage(MessageType.QUEST, "You slip and fail to hit the tree");
			}
			if (DataConversions.random(script, 1, 100) <= def.getFell() && !woodcuttingSkillcape(script, player)) {
				int stumpId;
				if (def.getLogId() == ItemId.LOGS.id() || def.getLogId() == ItemId.MAGIC_LOGS.id()) {
					stumpId = 4; //narrow tree stump
				} else {
					stumpId = 314; //wide tree stump
				}
				if (obj != null && obj.getID() == object.getID() && def.getRespawnTime() > 0) {
					GameObject newObject = new GameObject(player.getWorld(), object.getLocation(), stumpId, object.getDirection(), object.getType());
					player.getWorld().replaceGameObject(object, newObject);
					player.getWorld().delayedSpawnObject(obj.getLoc(), (int) config(script).scaledGameMs(def.getRespawnTime() * 1000L));
				}
				return;
			}
		} else {
			player.playerServerMessage(MessageType.QUEST, "You slip and fail to hit the tree");
			if (!isbatchcomplete(script)) {
				GameObject checkObj = player.getViewArea().getGameObject(object.getID(), object.getX(), object.getY());
				if (checkObj == null) {
					return;
				}
			}
		}

		// If tree has felled, stop the batch.
		GameObject obj = player.getViewArea().getGameObject(object.getID(), object.getX(), object.getY());
		if (obj == null) {
			stopbatch(script);
			return;
		}

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			delay(script);
			batchWoodcutting(script, player, object, def, axeId);
		}
	}

	@Override
	public void onOpLoc(Script script, final Player player, final GameObject object, final String command) {
		final ObjectWoodcuttingDef def = player.getWorld().getServer().getEntityHandler().getObjectWoodcuttingDef(object.getID());
		if (command.equals("chop") && def != null && object.getID() != 245) {
			if (player.getConfig().GATHER_TOOL_ON_SCENERY) {
				player.playerServerMessage(MessageType.QUEST, "You need to use the axe on the tree to chop it");
				return;
			}
			handleWoodcutting(script, object, player, player.click);
		}
	}

	/**
	 * Should we get a log from the tree?
	 */
	public boolean getLog(Script script, ObjectWoodcuttingDef def, int woodcutLevel, int axeId) {
		double roll = fastrsc.content.api.util.rsc.DataConversions.randomDouble(script);
		return def.getRate(woodcutLevel, axeId) > roll;
	}

	public static int getExpRetro(int level, int baseExp) {
		return (int) ((baseExp + (level * 1.75)) * 4);
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject object, Item item) {
		final ObjectWoodcuttingDef def = player.getWorld().getServer().getEntityHandler().getObjectWoodcuttingDef(object.getID());
		if (inArray(item.getCatalogId(), Formulae.woodcuttingAxeIDs) && (player.getConfig().GATHER_TOOL_ON_SCENERY || !player.getClientLimitations().supportsClickWoodcut)
			&& def != null && object.getID() != 245) {
			handleWoodcutting(script, object, player, 0);
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		final ObjectWoodcuttingDef def = player.getWorld().getServer().getEntityHandler().getObjectWoodcuttingDef(obj.getID());
		return (inArray(item.getCatalogId(), Formulae.woodcuttingAxeIDs) && (player.getConfig().GATHER_TOOL_ON_SCENERY || !player.getClientLimitations().supportsClickWoodcut)
			&& def != null && obj.getID() != 245);
	}

	private boolean woodcuttingSkillcape(Script script, final Player player) {
		if (SkillCapes.shouldActivate(player, ItemId.WOODCUTTING_CAPE)) {
			mes(script, "@gre@Your woodcutting cape prevents the tree from falling");
			return true;
		}
		return false;
	}
}
