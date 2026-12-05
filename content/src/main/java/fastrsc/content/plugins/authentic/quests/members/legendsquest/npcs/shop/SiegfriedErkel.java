package fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.shop;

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

public final class SiegfriedErkel extends AbstractShop {

	private final Shop shop = new Shop(false, 60000, 150, 50, 2,
		new Item(ItemId.MITHRIL_SEED.id(), 6), new Item(ItemId.DUSTY_KEY.id(), 5), new Item(ItemId.SILVERLIGHT.id(), 4),
		new Item(ItemId.MAZE_KEY.id(), 3), new Item(ItemId.RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(), 1), new Item(ItemId.CAPE_OF_LEGENDS.id(), 3));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (player.getQuestStage(Quests.LEGENDS_QUEST) != -1) {
			npcsay(script, player, n, "I'm sorry but the services of this shop are only for ",
				"the pleasure of those who are rightfull members of the ",
				"Legends Guild. I would get into serious trouble if I sold ",
				"a non-member an item from this store.");
		} else {
			npcsay(script, player, n, "Hello there and welcome to the shop of useful items.",
				"Can I help you at all?");
			int option = multi(script, player, n, "Yes please. What are you selling?",
				"No thanks");

			if (option == 0) {
				npcsay(script, player, n, "Take a look");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else if (option == 1) {
				npcsay(script, player, n, "Ok, well, if you change your mind, do pop back.");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SIEGFRIED_ERKLE.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{shop};
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public Shop getShop() {
		return shop;
	}
}
