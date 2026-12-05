package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class LundailOpenPk extends AbstractShop {

	private final Shop shop = new Shop(false, 500, 190, 60, 10, new Item(ItemId.AIR_RUNE.id(),
		50000), new Item(ItemId.FIRE_RUNE.id(), 50000), new Item(ItemId.WATER_RUNE.id(), 50000), new Item(ItemId.EARTH_RUNE.id(),
		50000), new Item(ItemId.MIND_RUNE.id(), 50000), new Item(ItemId.BODY_RUNE.id(), 50000), new Item(ItemId.CHAOS_RUNE.id(), 5000), new Item(ItemId.NATURE_RUNE.id(), 1500), new Item(ItemId.DEATH_RUNE.id(), 1500), new Item(ItemId.BLOOD_RUNE.id(), 1000));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		say(script, player, n, "well hello sir");
		npcsay(script, player, n, "hello brave adventurer",
			"how can i help you?");

		int option = multi(script, player, n, "what are you selling?",
			"what's that big old building behind us?");
		switch (option) {
			case 0:
				npcsay(script, player, n, "why, i sell rune stones",
					"i've got some good stuff, real powerful little rocks",
					"take a look");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;

			case 1:
				npcsay(script, player, n, "why that my friend...",
					"...is the mage battle arena",
					"top mages come from all over to compete in the arena",
					"few return back, most get fried...hence the smell");
				npcsay(script, player, n, "hmmm.. i did notice");
				break;

		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return player.getConfig().WANT_OPENPK_POINTS && n.getID() == NpcId.LUNDAIL.id();
	}

	@Override
	public Shop[] getShops(World word) {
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
