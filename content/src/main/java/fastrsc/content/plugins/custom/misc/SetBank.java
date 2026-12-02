package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.util.SystemUtil;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.database.impl.mysql.queries.logging.StaffLog;
import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.CommandTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.config;
import fastrsc.content.runtime.Script;

/**
 * Standalone admin command: ::setbank [player] [id or ItemId name] [amount]
 *
 * Sets the quantity of a given item in a player's bank to an exact amount,
 * adding or removing as needed. The amount may be 0 to clear the item entirely.
 *
 * Banks store every item as a single stack entry (catalogId + amount) regardless
 * of whether the item is stackable in the inventory, so the same add/remove logic
 * works for both stackable and non-stackable items.
 */
public final class SetBank implements CommandTrigger {

	public boolean blockCommand(Player player, String command, String[] args) {
		return SystemUtil.isEmbedded() && player.isAdmin() && command.equalsIgnoreCase("setbank");
	}

	@Override
	public void onCommand(Script script, final Player player, String command, String[] args) {
		if (!command.equalsIgnoreCase("setbank")) {
			return;
		}

		final String messagePrefix = config(script).MESSAGE_PREFIX;
		final String badSyntaxPrefix = config(script).BAD_SYNTAX_PREFIX;
		final String syntax = badSyntaxPrefix + command.toUpperCase() + " [player] [id or ItemId name] [amount]";

		if (args.length < 3) {
			player.message(syntax);
			return;
		}

		// Resolve the item id, accepting either a numeric id or an ItemId enum name.
		int id;
		try {
			id = Integer.parseInt(args[1]);
		} catch (NumberFormatException ex) {
			ItemId item = ItemId.getByName(args[1]);
			if (item == ItemId.NOTHING) {
				player.message(syntax);
				return;
			}
			id = item.id();
		}

		final ItemDefinition itemDef = player.getWorld().getServer().getEntityHandler().getItemDef(id);
		if (itemDef == null) {
			player.message(messagePrefix + "Invalid item id");
			return;
		}

		// Parse the target amount. 0 is allowed and clears the item from the bank.
		int amount;
		try {
			amount = Integer.parseInt(args[2]);
		} catch (NumberFormatException ex) {
			player.message(syntax);
			return;
		}
		if (amount < 0) {
			player.message(messagePrefix + "Amount must be 0 or greater");
			return;
		}

		final Player target = player.getWorld().getPlayer(DataConversions.usernameToHash(args[0]));
		if (target == null) {
			player.message(messagePrefix + "Invalid name or player is not online");
			return;
		}

		synchronized (target.getBank().getItems()) {
			final int current = target.getBank().countId(id);
			if (amount > current) {
				var _ = target.getBank().add(new Item(id, amount - current));
			} else if (amount < current) {
				var _ = target.getBank().remove(id, current - amount);
			}
		}

		final int finalCount = target.getBank().countId(id);
		final String itemName = itemDef.getName();

		if (finalCount == amount) {
			player.message(messagePrefix + "Set " + itemName + " in the bank of " + target.getUsername() + " to " + finalCount);
		} else {
			player.message(messagePrefix + "Set " + itemName + " in the bank of " + target.getUsername()
				+ " to " + finalCount + " (could not reach " + amount + ", the bank may be full)");
		}

		if (player.getUsernameHash() != target.getUsernameHash() && !player.isInvisibleTo(target)) {
			target.message(messagePrefix + "A staff member set your bank " + itemName + " to " + finalCount);
		}

		player.getWorld().getServer().getGameLogger().addQuery(new StaffLog(player, 22,
			messagePrefix + "Set bank " + itemName + " (id " + id + ") of " + target.getUsername() + " to " + finalCount));
	}
}
