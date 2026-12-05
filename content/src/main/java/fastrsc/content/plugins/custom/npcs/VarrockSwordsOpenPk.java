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

public final class VarrockSwordsOpenPk extends AbstractShop {

	private final Shop shop = new Shop(false, 500, 100, 60, 2,
		new Item(ItemId.IRON_2_HANDED_SWORD.id(), 100),
		new Item(ItemId.STEEL_2_HANDED_SWORD.id(), 100),
		new Item(ItemId.BLACK_2_HANDED_SWORD.id(), 100),
		new Item(ItemId.MITHRIL_2_HANDED_SWORD.id(), 100),
		new Item(ItemId.ADAMANTITE_2_HANDED_SWORD.id(), 100),
		new Item(ItemId.IRON_BATTLE_AXE.id(), 100),
		new Item(ItemId.STEEL_BATTLE_AXE.id(), 100),
		new Item(ItemId.BLACK_BATTLE_AXE.id(), 100),
		new Item(ItemId.MITHRIL_BATTLE_AXE.id(), 100),
		new Item(ItemId.ADAMANTITE_BATTLE_AXE.id(), 100),
		new Item(ItemId.RUBY_AMULET_OF_STRENGTH.id(), 100));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return player.getConfig().WANT_OPENPK_POINTS && (n.getID() == NpcId.SHOPKEEPER_VARROCK_SWORD.id() || n.getID() == NpcId.SHOP_ASSISTANT_VARROCK_SWORD.id());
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
		if (n.getID() == NpcId.SHOPKEEPER_VARROCK_SWORD.id() || n.getID() == NpcId.SHOP_ASSISTANT_VARROCK_SWORD.id()) {
			npcsay(script, player, n, "Hello bold adventurer",
				"Can I interest you in some swords?");

			final String[] options = new String[]{"Yes please",
				"No, I'm OK for swords right now"};
			int option = multi(script, player, n, options);
			switch (option) {
				case 0:
					player.setAccessingShop(shop);
					ActionSender.showShop(player, shop);
					break;
				case 1:
					npcsay(script, player, n, "Come back if you need any");
					break;
			}
		}
	}
}
