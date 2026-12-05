package fastrsc.content.plugins.authentic.npcs.brimhaven;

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
import static fastrsc.content.plugins.authentic.quests.free.ShieldOfArrav.isBlackArmGang;
import fastrsc.content.runtime.Script;

public class AlfonseTheWaiter extends AbstractShop {

	private final Shop shop = new Shop(false, 10000, 110, 75, 2,
		new Item(ItemId.HERRING.id(), 5), new Item(ItemId.COD.id(), 5),
		new Item(ItemId.TUNA.id(), 5), new Item(ItemId.LOBSTER.id(), 3), new Item(ItemId.SWORDFISH.id(), 2));

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.ALFONSE_THE_WAITER.id()) {
			npcsay(script, player, n, "Welcome to the shrimp and parrot",
				"Would you like to order sir?");
			int menu;
			if (isBlackArmGang(player) || (player.getQuestStage(Quests.HEROS_QUEST) != 1 && player.getQuestStage(Quests.HEROS_QUEST) != 2 && !player.getCache().hasKey("pheonix_mission") && !player.getCache().hasKey("pheonix_alf"))) {
				menu = multi(script, player, n,
					"Yes please",
					"No thankyou");
			} else {
				menu = multi(script, player, n,
					"Yes please",
					"No thankyou",
					"Do you sell Gherkins?");
			}
			if (menu == 0) {
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else if (menu == 2) {
				npcsay(script, player, n, "Hmm ask Charlie the cook round the back",
					"He may have some Gherkins for you");
				mes(script, "Alfonse winks");
				delay(script, 3);
				player.getCache().store("talked_alf", true);
				player.getCache().remove("pheonix_alf");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.ALFONSE_THE_WAITER.id();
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
