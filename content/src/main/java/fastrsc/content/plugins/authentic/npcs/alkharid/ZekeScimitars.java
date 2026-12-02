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

public final class ZekeScimitars extends AbstractShop {

	private final Shop shop = new Shop(false, 25000, 100, 55, 2,
		new Item(ItemId.BRONZE_SCIMITAR.id(), 5),
		new Item(ItemId.IRON_SCIMITAR.id(), 3),
		new Item(ItemId.STEEL_SCIMITAR.id(), 2),
		new Item(ItemId.MITHRIL_SCIMITAR.id(), 1)
	);

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.ZEKE.id();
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
		final String[] options;
		npcsay(script, player, n, player.getText("ZekeAThousandGreetings"));
		if (player.getQuestStage(Quests.FAMILY_CREST) <= 2 || player.getQuestStage(Quests.FAMILY_CREST) >= 5) {
			options = new String[]{
				"Do you want to trade?",
				"Nice cloak"
			};
		} else {
			options = new String[]{
				"Do you want to trade?",
				"Nice cloak",
				"I'm in search of a man named adam fitzharmon"
			};
		}

		int option = multi(script, player, n, options);
		if (option == 0) {
			npcsay(script, player, n, "Yes, certainly", "I deal in scimitars");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (option == 1) {
			npcsay(script, player, n, "Thank you");
		} else if (option == 2) {
			npcsay(script, player, n, "I haven't seen him",
					"I'm sure if he's been to Al Kharid recently",
					"Someone around here will have seen him though");
		}
	}
}
