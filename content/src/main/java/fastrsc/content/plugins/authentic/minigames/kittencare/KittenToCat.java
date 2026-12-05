package fastrsc.content.plugins.authentic.minigames.kittencare;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Minigames;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.MiniGameInterface;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;
import java.util.List;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class KittenToCat implements MiniGameInterface, CatGrowthTrigger, DropObjTrigger,
	OpInvTrigger, UseInvTrigger, UseNpcTrigger {

	protected static final int BASE_FACTOR = 16;

	@Override
	public int getMiniGameId() {
		return Minigames.KITTEN_CARE;
	}

	@Override
	public String getMiniGameName() {
		return "Kitten Care (members)";
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		//mini-quest complete handled already
	}

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return item.getCatalogId() == ItemId.KITTEN.id();
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		if (item.getCatalogId() == ItemId.KITTEN.id()) {
			int totalReleased = 1;
			if (player.getCache().hasKey("kittens_released")) {
				totalReleased += player.getCache().getInt("kittens_released");
			}
			player.getCache().set("kittens_released", totalReleased);
			var _ = player.getCarriedItems().remove(new Item(ItemId.KITTEN.id()));
			mes(script, "you drop the kitten");
			delay(script, 2);
			mes(script, "it's upset and runs away");
			delay(script);
		}

		KittenState state = new KittenState();
		state.saveState(player);
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.KITTEN.id()
			|| (item.getCatalogId() == ItemId.CAT.id() && player.getConfig().WANT_EXTENDED_CATS_BEHAVIOR);
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.KITTEN.id()) {
			mes(script, "you softly stroke the kitten");
			delay(script, 3);
			mes(script, "@yel@kitten:..purr..purr..");
			delay(script, 3);
			mes(script, "the kitten appreciates the attention");
			delay(script);

			reduceKittensLoneliness(player);
		} else if (item.getCatalogId() == ItemId.CAT.id() && config(script).WANT_EXTENDED_CATS_BEHAVIOR) {
			mes(script, "you softly stroke the cat");
			delay(script, 3);
			mes(script, "@yel@cat:..purr..purr..");
			delay(script, 3);
			mes(script, "it appreciates the attention");
			delay(script);
		}
	}

	public void entertainCat(Script script, Item item, Player player, boolean isGrown) {
		if (item.getCatalogId() == ItemId.BALL_OF_WOOL.id()) {
			if (!isGrown) {
				mes(script, "your kitten plays around with the ball of wool");
				delay(script, 3);
				mes(script, "it seems to love pouncing on it");
				delay(script, 3);

				reduceKittensLoneliness(player);
			} else {
				mes(script, "your cat plays around with the ball of wool");
				delay(script, 3);
				mes(script, "it seems to love pouncing on it");
				delay(script, 3);
			}
		} else if (item.getCatalogId() == ItemId.WOOL.id()) {
			if (!isGrown) {
				mes(script, "your kitten plays around with the wool");
				delay(script, 3);
				mes(script, "it seems to be enjoying itself");
				delay(script, 3);

				reduceKittensLoneliness(player);
			} else {
				mes(script, "your cat plays around with the wool");
				delay(script, 3);
				mes(script, "it seems to be enjoying itself");
				delay(script, 3);
			}
		}
	}

	public void feedCat(Script script, Item item, Player player, boolean isGrown) {
		boolean feeded = false;
		switch (ItemId.getById(item.getCatalogId())) {
		case MILK:
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BUCKET.id()));
			if(!isGrown) {
				mes(script, "you give the kitten the milk");
				delay(script, 3);
				mes(script, "the kitten quickly laps it up then licks his paws");
				delay(script, 3);
			} else {
				mes(script, "you give the cat the milk");
				delay(script, 3);
				mes(script, "the kitten quickly laps it up then licks his paws");
				delay(script, 3);
			}
			feeded = true;
			break;
		case RAW_SHRIMP:
		case RAW_SARDINE:
		case SEASONED_SARDINE:
		case SARDINE:
		case RAW_ANCHOVIES:
		case RAW_TROUT:
		case TROUT:
		case RAW_SALMON:
		case SALMON:
		case RAW_TUNA:
		case TUNA:
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
			if(!isGrown) {
				mes(script, "you give the kitten the " + item.getDef(player.getWorld()).getName(),
						"the kitten quickly eats it up then licks his paws");
			} else {
				mes(script, "you give the cat the " + item.getDef(player.getWorld()).getName(),
						"it quickly eat's them up and licks its paws");
			}
			feeded = true;
			break;
		default:
			break;
		}

		if (feeded && !isGrown)
			reduceKittensHunger(player);
	}

	private void reduceKittensLoneliness(Player player) {
		KittenState state = new KittenState();
		state.loadState(player);
		int loneliness = state.getLoneliness();
		if (loneliness >= BASE_FACTOR) {
			state.setLoneliness(loneliness - BASE_FACTOR);
			state.saveState(player);
		}
	}

	private void reduceKittensHunger(Player player) {
		KittenState state = new KittenState();
		state.loadState(player);
		int hunger = state.getHunger();
		if (hunger >= BASE_FACTOR) {
			state.setHunger(hunger - BASE_FACTOR);
			state.saveState(player);
		}
	}

	@Override
	public boolean blockCatGrowth(Player player) {
		return player.getCarriedItems().hasCatalogID(ItemId.KITTEN.id());
	}

	@Override
	public void onCatGrowth(Script script, Player player) {
		if (player.getCarriedItems().hasCatalogID(ItemId.KITTEN.id())) {
			// no events in memory, check in cache
			KittenState state = new KittenState();
			state.loadState(player);
			int kittenHunger = state.getHunger();
			int kittenLoneliness = state.getLoneliness();
			int kittenEvents = state.getEvents();

			int changeHunger = DataConversions.random(script, 4, 6);
			int changeLoneliness = DataConversions.random(script, 4, 6);

			// trigger only if the gauges have passed to the next tenth digit
			boolean tHunger = ((kittenHunger + changeHunger) / BASE_FACTOR) - (kittenHunger / BASE_FACTOR) > 0;
			boolean tLoneliness = ((kittenLoneliness + changeLoneliness) / BASE_FACTOR) - (kittenLoneliness / BASE_FACTOR) > 0;

			kittenHunger += changeHunger;
			kittenLoneliness += changeLoneliness;

			List<String> messages = new ArrayList<String>();
			// hungry and lonely
			if (tHunger && tLoneliness) {
				messages = KittenMessageSolver.messagesCombined(kittenHunger, kittenLoneliness);
				kittenEvents++;
			}
			// just hungry
			else if (tHunger) {
				messages = KittenMessageSolver.messagesHunger(kittenHunger);
				kittenEvents++;
			}
			// just lonely
			else if (tLoneliness) {
				messages = KittenMessageSolver.messagesLoneliness(kittenLoneliness);
				kittenEvents++;
			}

			for (String message : messages) {
				player.message(message);
			}

			// kitten runs off - reset counters
			if (kittenHunger >= 4*BASE_FACTOR || kittenLoneliness >= 4*BASE_FACTOR) {
				int totalReleased = 1;
				if (player.getCache().hasKey("kittens_released")) {
					totalReleased += player.getCache().getInt("kittens_released");
				}
				player.getCache().set("kittens_released", totalReleased);
				var _ = player.getCarriedItems().remove(new Item(ItemId.KITTEN.id()));
				kittenEvents = kittenHunger = kittenLoneliness = 0;
			}
			// kitten grows to cat - replace and reset counters
			else if (kittenEvents >= 32) {
				int totalRaised = 1;
				if (player.getCache().hasKey("kittens_raised")) {
					totalRaised += player.getCache().getInt("kittens_raised");
				}

				var _ = player.getCarriedItems().remove(new Item(ItemId.KITTEN.id()));
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.CAT.id()));
				player.getCache().set("kittens_raised", totalRaised);
				kittenEvents = kittenHunger = kittenLoneliness = 0;
				mes(script, "you're kitten has grown into a healthy cat");
				delay(script, 2);
				mes(script, "it can hunt for its self now");
				delay(script, 2);
			}

			state.setEvents(kittenEvents);
			state.setHunger(kittenHunger);
			state.setLoneliness(kittenLoneliness);
			state.saveState(player);
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return isFoodOnCat(item1, item2) || isEntertainmentForCat(item1, item2);
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (isFoodOnCat(item1, item2) || isEntertainmentForCat(item1, item2)) {
			boolean isGrownCat = item1.getCatalogId() != ItemId.KITTEN.id() && item2.getCatalogId() != ItemId.KITTEN.id();
			Item item;
			if (isGrownCat) {
				item = item1.getCatalogId() == ItemId.CAT.id() ? item2 : item1;
			} else {
				item = item1.getCatalogId() == ItemId.KITTEN.id() ? item2 : item1;
			}
			if (isEntertainmentForCat(item1, item2)) {
				entertainCat(script, item, player, isGrownCat);
			} else if (isFoodOnCat(item1, item2)) {
				feedCat(script, item, player, isGrownCat);
			}
		}
	}

	private boolean isEntertainmentForCat(Item item1, Item item2) {
		return compareItemsIds(item1, item2, ItemId.KITTEN.id(), ItemId.BALL_OF_WOOL.id())
				|| compareItemsIds(item1, item2, ItemId.CAT.id(), ItemId.BALL_OF_WOOL.id())
				|| compareItemsIds(item1, item2, ItemId.KITTEN.id(), ItemId.WOOL.id())
				|| compareItemsIds(item1, item2, ItemId.CAT.id(), ItemId.WOOL.id());
	}

	private boolean isFoodOnCat(Item item1, Item item2) {
		return ((item2.getCatalogId() == ItemId.KITTEN.id() || item2.getCatalogId() == ItemId.CAT.id()) && inArray(item1.getCatalogId(), ItemId.MILK.id(), ItemId.RAW_SHRIMP.id(), ItemId.RAW_SARDINE.id(), ItemId.SEASONED_SARDINE.id(),
				ItemId.SARDINE.id(), ItemId.RAW_ANCHOVIES.id(), ItemId.RAW_TROUT.id(), ItemId.TROUT.id(),
				ItemId.RAW_SALMON.id(), ItemId.SALMON.id(), ItemId.RAW_TUNA.id(), ItemId.TUNA.id())) ||
				((item1.getCatalogId() == ItemId.KITTEN.id() || item1.getCatalogId() == ItemId.CAT.id()) && inArray(item2.getCatalogId(), ItemId.MILK.id(), ItemId.RAW_SHRIMP.id(), ItemId.RAW_SARDINE.id(), ItemId.SEASONED_SARDINE.id(),
				ItemId.SARDINE.id(), ItemId.RAW_ANCHOVIES.id(), ItemId.RAW_TROUT.id(), ItemId.TROUT.id(),
				ItemId.RAW_SALMON.id(), ItemId.SALMON.id(), ItemId.RAW_TUNA.id(), ItemId.TUNA.id()));
	}

	@Override
	public boolean blockUseNpc(Player player, Npc n, Item item) {
		//only small rats
		return (item.getCatalogId() == ItemId.KITTEN.id() || item.getCatalogId() == ItemId.CAT.id()) && n.getID() == NpcId.RAT_WITCHES_POTION.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc n, Item item) {
		if (item.getCatalogId() == ItemId.KITTEN.id() && n.getID() == NpcId.RAT_WITCHES_POTION.id()) {
			player.message("it pounces on the rat...");
			if (DataConversions.random(script, 0,9) == 0) {
				n.face(player);
				delay(script);
				n.remove();
				delay(script, 2);
				//possibly non kosher
				mes(script, "...and quickly gobbles it up");
				delay(script, 3);
				mes(script, "it returns to your satchel licking it's paws");
				delay(script, 3);

				reduceKittensLoneliness(player);
			}
		} else if (item.getCatalogId() == ItemId.CAT.id() && n.getID() == NpcId.RAT_WITCHES_POTION.id()) {
			player.message("the cat pounces on the rat...");
			n.face(player);
			delay(script);
			n.remove();
			delay(script, 2);
			mes(script, "...and quickly gobbles it up");
			delay(script, 3);
			mes(script, "it returns to your satchel licking it's paws");
			delay(script, 3);
		}
	}
}
