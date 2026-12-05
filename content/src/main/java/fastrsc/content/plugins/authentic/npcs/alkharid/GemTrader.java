package fastrsc.content.plugins.authentic.npcs.alkharid;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class GemTrader extends AbstractShop {

	private final Shop shop = new Shop(false, 60000 * 10, 100, 70, 3,
		new Item(ItemId.UNCUT_SAPPHIRE.id(), 1),
		new Item(ItemId.UNCUT_EMERALD.id(), 1),
		new Item(ItemId.UNCUT_RUBY.id(), 0),
		new Item(ItemId.UNCUT_DIAMOND.id(), 0),
		new Item(ItemId.SAPPHIRE.id(), 1),
		new Item(ItemId.EMERALD.id(), 1),
		new Item(ItemId.RUBY.id(), 0),
		new Item(ItemId.DIAMOND.id(), 0)
	);

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.GEM_TRADER.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{shop};
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public Shop getShop() {
		return shop;
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (n.getID() == NpcId.GEM_TRADER.id()) {
			npcsay(script, player, n, player.getText("GemTraderGoodDayToYou"), "Would you be interested in buying some gems?");

			final String[] options;
			if (player.getQuestStage(Quests.FAMILY_CREST) <= 2 || player.getQuestStage(Quests.FAMILY_CREST) >= 5) {
				options = new String[]{
					"Yes please",
					"No thankyou"
				};
			} else {
				options = new String[]{
					"Yes please",
					"No thankyou",
					"I'm in search of a man named adam fitzharmon"
				};
			}
			int option = multi(script, player, n, false, options);

			if (option == 0) {
				say(script, player, n, "Yes please");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else if (option == 1) {
				say(script, player, n, "No thankyou");
			} else if (option == 2) {
				say(script, player, n, "I'm in search of a man named Adam Fitzharmon");
				npcsay(script, player,
					n,
					"Fitzharmon eh?",
					"Thats the name of a Varrocian noble family if I'm not mistaken",
					"I have seen a man of that persuasion about the place as of late",
					"Wearing a poncey yellow cape",
					"Came to my store, said he was after jewelry made from the perfect gold",
					"Whatever that means",
					"He's round about the desert still, looking for the perfect gold",
					"He'll be somewhere where he might get some gold I'd wager",
					"He might even be desperate enough to brave the scorpions");
				player.updateQuestStage(Quests.FAMILY_CREST, 4);
			}
		}
	}
}
