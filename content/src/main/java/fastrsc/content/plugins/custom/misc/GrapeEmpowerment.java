package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Optional;
import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GrapeEmpowerment implements UseInvTrigger {

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (item1.getItemStatus().getNoted() || item2.getItemStatus().getNoted()) return;

		if (!config(script).MEMBER_WORLD || !config(script).WANT_HARVESTING) {
			player.message("Nothing interesting happens");
			return;
		}

		if (compareItemsIds(item1, item2, ItemId.GRAPES.id(), ItemId.HOLY_SYMBOL_OF_SARADOMIN.id())) {
			if (player.getLocation().isInZamorakMonksPlace()) {
				Npc monk = addnpc(player.getWorld(), NpcId.MONK_OF_ZAMORAK.id(), player.getX(), player.getY(), (int) TimeUnit.SECONDS.toMillis(120));
				if (monk != null) {
					delay(script);
					npcsay(script, player, monk, "How dare you go blessing in Saradomins name");
					delay(script);
					monk.setChasing(player);
					return;
				}
			} else if (!player.getLocation().isInSaradominMonksPlace()) {
				player.message("Nothing seems to occur");
				return;
			}

			if (player.getLevel(Skill.HARVESTING.id()) < 85) {
				player.playerServerMessage(MessageType.QUEST, "Your harvesting level is not high enough");
				player.playerServerMessage(MessageType.QUEST, "to hold blessed grapes and they would just wither");
				delay(script, 2);
				player.playerServerMessage(MessageType.QUEST, "You need a harvesting level of 85 to bless the grapes");
				return;
			}

			if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.MONKS_ROBE_TOP.id())
				&& !player.getCarriedItems().getEquipment().hasEquipped(ItemId.MONKS_ROBE_BOTTOM.id())) {
				player.playerServerMessage(MessageType.QUEST, "Your faith in Saradomin is not strong enough");
				delay(script, 2);
				player.playerServerMessage(MessageType.QUEST, "You need to be wearing the set of monk robes to bless the grapes");
				return;
			}

			int repeat = 1;
			int currentPrayer = player.getSkills().getLevel(Skill.PRAYER.id());
			if (currentPrayer < 1) {
				player.message("You do not feel devout enough to bless the grapes");
				delay(script, 2);
				player.message("Try recharging your prayer points");
				return;
			}

			if (config(script).BATCH_PROGRESSION) {
				repeat = Math.min(player.getCarriedItems().getInventory().countId(ItemId.GRAPES.id()),
					currentPrayer);
			}

			startbatch(script, repeat);
			batchPower(script, player, new Item(ItemId.GRAPES.id()), ItemId.GRAPES_OF_SARADOMIN.id(), "You bless the grapes");

			return;
		} else if (compareItemsIds(item1, item2, ItemId.GRAPES.id(), ItemId.UNHOLY_SYMBOL_OF_ZAMORAK.id())) {
			if (player.getLocation().isInSaradominMonksPlace()) {
				Npc monk = addnpc(player.getWorld(), NpcId.MONK.id(), player.getX(), player.getY(), (int) TimeUnit.SECONDS.toMillis(120));
				if (monk != null) {
					delay(script);
					npcsay(script, player, monk, "You better stop cursing around on Zamoraks name");
					delay(script);
					monk.setChasing(player);
					return;
				}
			} else if (!player.getLocation().isInZamorakMonksPlace()) {
				player.message("Nothing seems to occur");
				return;
			}

			if (player.getLevel(Skill.HARVESTING.id()) < 85) {
				player.playerServerMessage(MessageType.QUEST, "Your harvesting level is not high enough");
				player.playerServerMessage(MessageType.QUEST, "to hold cursed grapes and they would just wither");
				delay(script, 2);
				player.playerServerMessage(MessageType.QUEST, "You need a harvesting level of 85 to curse the grapes");
				return;
			}

			if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.ROBE_OF_ZAMORAK_TOP.id())
				&& !player.getCarriedItems().getEquipment().hasEquipped(ItemId.ROBE_OF_ZAMORAK_BOTTOM.id())) {
				player.playerServerMessage(MessageType.QUEST, "Your faith in Zamorak is not strong enough");
				delay(script, 2);
				player.playerServerMessage(MessageType.QUEST, "You need to be wearing the set of zamorak robes to curse the grapes");
				return;
			}

			int repeat = 1;
			int currentPrayer = player.getSkills().getLevel(Skill.PRAYER.id());
			if (currentPrayer < 1) {
				player.message("You do not feel devout enough to curse the grapes");
				delay(script, 2);
				player.message("Try recharging your prayer points");
				return;
			}

			if (config(script).BATCH_PROGRESSION) {
				repeat = Math.min(player.getCarriedItems().getInventory().countId(ItemId.GRAPES.id()),
					currentPrayer);
			}

			startbatch(script, repeat);
			batchPower(script, player, new Item(ItemId.GRAPES.id()), ItemId.GRAPES_OF_ZAMORAK.id(), "You curse the grapes");

			return;
		} else if (compareItemsIds(item1, item2, ItemId.GRAPES_OF_SARADOMIN.id(), ItemId.JUG_OF_WATER.id())) {
			makePowerfulWine(script, player, item1, item2, ItemId.WINE_OF_SARADOMIN.id());
		} else if (compareItemsIds(item1, item2, ItemId.GRAPES_OF_ZAMORAK.id(), ItemId.JUG_OF_WATER.id())) {
			makePowerfulWine(script, player, item1, item2, ItemId.WINE_OF_ZAMORAK.id());
		}
	}

	private void makePowerfulWine(Script script, Player player, Item item1, Item item2, int resultWineId) {
		if (player.getSkills().getLevel(Skill.COOKING.id()) < 70) {
			player.message("You need level 70 cooking to do this");
			return;
		}
		if (player.getCarriedItems().getInventory().contains(item1)
			&& player.getCarriedItems().getInventory().contains(item2)) {
			if (player.getSkills().getLevel(Skill.COOKING.id()) < 70) {
				player.playerServerMessage(MessageType.QUEST, "You need level 70 cooking to do this");
				return;
			}

			int repeat = 1;
			if (config(script).BATCH_PROGRESSION) {
				repeat = Math.min(player.getCarriedItems().getInventory().countId(item1.getCatalogId(), Optional.of(false)),
					player.getCarriedItems().getInventory().countId(item2.getCatalogId(), Optional.of(false)));
			}

			startbatch(script, repeat);
			batchPowerfulWineMaking(script, player, item1, item2, resultWineId);
		}
	}

	private void batchPowerfulWineMaking(Script script, Player player, Item item1, Item item2, int resultWineId) {
		player.playerServerMessage(MessageType.QUEST, "You squeeze the grapes into the jug");
		// The grapes or the jug may be gone after the last pass, a deliberate deviation (design §2, U179).
		if (!ifheld(player, item1.getCatalogId(), 1) || !ifheld(player, item2.getCatalogId(), 1)) return;
		var _ = player.getCarriedItems().remove(new Item(item1.getCatalogId()));
		var _ = player.getCarriedItems().remove(new Item(item2.getCatalogId()));
		delay(script, 5);
		if (Formulae.calcProductionSuccessfulLegacy(script, 70, player.getSkills().getLevel(Skill.COOKING.id()), true, 105)) {
			player.playerServerMessage(MessageType.QUEST, "You make some powerful wine");
			var _ = player.getCarriedItems().getInventory().add(new Item(resultWineId));
			player.incExp(Skill.COOKING.id(), 550, true);
		} else {
			player.playerServerMessage(MessageType.QUEST, "You accidentally make some bad wine");
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BAD_OR_UNFERMENTED_WINE.id()));
		}

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			delay(script);
			batchPowerfulWineMaking(script, player, item1, item2, resultWineId);
		}
	}

	private void batchPower(Script script, Player player, Item grapes, int poweredGrapesId, String processString) {
		grapes = player.getCarriedItems().getInventory().get(
			player.getCarriedItems().getInventory().getLastIndexById(grapes.getCatalogId(), Optional.of(false)));

		if (grapes == null) return;

		player.message(processString);
		var _ = player.getCarriedItems().remove(grapes);
		boolean sendUpdate = player.getClientLimitations().supportsSkillUpdate;
		player.getSkills().setLevel(Skill.PRAYER.id(), player.getSkills().getLevel(Skill.PRAYER.id()) - 1, sendUpdate);
		if (!sendUpdate) {
			player.getSkills().sendUpdateAll();
		}
		give(player, poweredGrapesId, 1);
		delay(script);

		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchPower(script, player, grapes, poweredGrapesId, processString);
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.GRAPES.id(), ItemId.HOLY_SYMBOL_OF_SARADOMIN.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.GRAPES.id(), ItemId.UNHOLY_SYMBOL_OF_ZAMORAK.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.GRAPES_OF_SARADOMIN.id(), ItemId.JUG_OF_WATER.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.GRAPES_OF_ZAMORAK.id(), ItemId.JUG_OF_WATER.id()))
			return true;
		return false;
	}
}
