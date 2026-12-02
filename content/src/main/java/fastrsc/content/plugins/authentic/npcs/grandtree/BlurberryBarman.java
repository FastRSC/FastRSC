package fastrsc.content.plugins.authentic.npcs.grandtree;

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

public final class BlurberryBarman extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 25, 1, new Item(ItemId.BLURBERRY_BARMAN_FRUIT_BLAST.id(), 10), new Item(ItemId.BLURBERRY_BARMAN_BLURBERRY_SPECIAL.id(), 10), new Item(ItemId.BLURBERRY_BARMAN_WIZARD_BLIZZARD.id(), 10), new Item(ItemId.BLURBERRY_BARMAN_PINEAPPLE_PUNCH.id(), 10), new Item(ItemId.BLURBERRY_BARMAN_SGG.id(), 10), new Item(ItemId.BLURBERRY_BARMAN_CHOCOLATE_SATURDAY.id(), 10), new Item(ItemId.BLURBERRY_BARMAN_DRUNK_DRAGON.id(), 10));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "good day to you", "can i get you drink?");
		int opt = multi(script, player, n, false, //do not send over
			"what do you have?", "no thanks");
		if (opt == 0) {
			say(script, player, n, "what do you have");
			npcsay(script, player, n, "take a look");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (opt == 1) {
			say(script, player, n, "no thanks");
			npcsay(script, player, n, "ok, take it easy");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BLURBERRY_BARMAN.id();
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
