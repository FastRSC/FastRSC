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

public final class RanaelSkirt extends AbstractShop {

	private final Shop shop = new Shop(false, 25000, 100, 65, 1,
		new Item(ItemId.BRONZE_PLATED_SKIRT.id(), 5),
		new Item(ItemId.IRON_PLATED_SKIRT.id(), 3),
		new Item(ItemId.STEEL_PLATED_SKIRT.id(), 2),
		new Item(ItemId.BLACK_PLATED_SKIRT.id(), 1),
		new Item(ItemId.MITHRIL_PLATED_SKIRT.id(), 1),
		new Item(ItemId.ADAMANTITE_PLATED_SKIRT.id(), 1)
	);

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.RANAEL.id();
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
		npcsay(script, player, n, "Do you want to buy any armoured skirts?",
			"Designed especially for ladies who like to fight");
		if (player.getQuestStage(Quests.FAMILY_CREST) <= 2 || player.getQuestStage(Quests.FAMILY_CREST) >= 5) {
			options = new String[]{
				"Yes please",
				"No thank you that's not my scene"
			};
		} else {
			options = new String[]{
				"Yes please",
				"No thank you that's not my scene",
				"I'm in search of a man named adam fitzharmon"
			};
		}
		int option = multi(script, player, n, false, options);

		if (option == 0) {
			say(script, player, n, "Yes Please");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (option == 1) {
			say(script, player, n, "No thank you that's not my scene");
		} else if (option == 2) {
			say(script, player, n, "I'm in search of a man named adam fitzharmon");
			npcsay(script, player, n, "I haven't seen him",
					"I'm sure if he's been to Al Kharid recently",
					"Someone around here will have seen him though");
		}
	}
}
