package fastrsc.content.plugins.custom.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class RunecraftPotion implements OpInvTrigger {

	public static final int[] runecraftPotions = new int[] {
		ItemId.FULL_RUNECRAFT_POTION.id(),
		ItemId.TWO_RUNECRAFT_POTION.id(),
		ItemId.ONE_RUNECRAFT_POTION.id(),
		ItemId.FULL_SUPER_RUNECRAFT_POTION.id(),
		ItemId.TWO_SUPER_RUNECRAFT_POTION.id(),
		ItemId.ONE_SUPER_RUNECRAFT_POTION.id()
	};

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		if (!command.equalsIgnoreCase("drink"))
			return false;

		int id = item.getCatalogId();

		return inArray(id, runecraftPotions);
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (!config(script).WANT_RUNECRAFT)
			return;

		int id = item.getCatalogId();

		if (id == ItemId.FULL_RUNECRAFT_POTION.id())
			useRunecraftPotion(script, player, item, ItemId.TWO_RUNECRAFT_POTION.id(), false, 2);
		else if (id == ItemId.TWO_RUNECRAFT_POTION.id())
			useRunecraftPotion(script, player, item, ItemId.ONE_RUNECRAFT_POTION.id(), false, 1);
		else if (id == ItemId.ONE_RUNECRAFT_POTION.id())
			useRunecraftPotion(script, player, item, ItemId.EMPTY_VIAL.id(), false, 0);
		else if (id == ItemId.FULL_SUPER_RUNECRAFT_POTION.id())
			useRunecraftPotion(script, player, item, ItemId.TWO_SUPER_RUNECRAFT_POTION.  id(), true, 2);
		else if (id == ItemId.TWO_SUPER_RUNECRAFT_POTION.id())
			useRunecraftPotion(script, player, item, ItemId.ONE_SUPER_RUNECRAFT_POTION.  id(), true, 1);
		else if (id == ItemId.ONE_SUPER_RUNECRAFT_POTION.id())
			useRunecraftPotion(script, player, item, ItemId.EMPTY_VIAL.id(), true, 0);
	}

	private static void useRunecraftPotion(Script script, Player player, final Item item, final int newItem, final boolean superPot, final int left) {
		int affectedStat = Skill.RUNECRAFT.id();
		if (player.getConfig().WAIT_TO_REBOOST && isstatup(player, affectedStat)) {
			player.playerServerMessage(MessageType.QUEST, "You already have boosted " + player.
getWorld().getServer().getConstants().getSkills().getSkillName(affectedStat));
			return;
		}

		if (player.getCarriedItems().remove(item) == -1) return;
		player.message("You drink some of your " + item.getDef(player.getWorld()).getName().toLowerCase());
		var _ = player.getCarriedItems().getInventory().add(new Item(newItem));
		int newStat;
		// TODO Should probably put the boost values in some kind of configuration or definition at some point.
		addstat(player, Skill.RUNECRAFT.id(), superPot ? 6 : 3, 0);
		delay(script, 2);
		if (left <= 0) {
			player.message("You have finished your potion");
		} else {
			player.message("You have " + left + " doses of potion left");
		}
	}
}
