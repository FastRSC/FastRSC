package fastrsc.content.plugins.authentic.npcs.shilo;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Yanni implements TalkNpcTrigger, UseNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.YANNI.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		int countItemsInterest = 0;
		if (n.getID() == NpcId.YANNI.id()) {
			say(script, player, n, "Hello there!");
			npcsay(script, player, n, "Greetings Bwana!",
					"My name is Yanni and I buy and sell antiques ",
					"and other interesting items.",
					"If you have any interesting items that you might",
					"want to sell me, please let me see them and I'll",
					"offer you a fair price.",
					"Would you like me to have a look at your items",
					"and give you a quote?");
			int menu = multi(script, player, n,
					"Yes please!",
					"Maybe some other time?");
			if (menu == 0) {
				npcsay(script, player, n, "Great Bwana!");
				if (player.getCarriedItems().hasCatalogID(ItemId.BONE_KEY.id(), Optional.of(false))) {
					npcsay(script, player, n, "I'll give you 100 Gold for the Bone Key.");
					countItemsInterest++;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.STONE_PLAQUE.id(), Optional.of(false))) {
					npcsay(script, player, n, "I'll give you 100 Gold for the Stone-Plaque.");
					countItemsInterest++;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.TATTERED_SCROLL.id(), Optional.of(false))) {
					npcsay(script, player, n, "I'll give you 100 Gold for your tattered scroll");
					countItemsInterest++;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.CRUMPLED_SCROLL.id(), Optional.of(false))) {
					npcsay(script, player, n, "I'll give you 100 Gold for your crumpled scroll");
					countItemsInterest++;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.BERVIRIUS_TOMB_NOTES.id(), Optional.of(false))) {
					npcsay(script, player, n, "I'll give you 100 Gold for your Bervirius Tomb Notes.");
					countItemsInterest++;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.LOCATING_CRYSTAL.id(), Optional.of(false))) {
					npcsay(script, player, n, "WOW! I'll give you 500 Gold for your Locating Crystal!");
					countItemsInterest++;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.BEADS_OF_THE_DEAD.id(), Optional.of(false))) {
					npcsay(script, player, n, "Great I'll give you 1000 Gold for your Beads of the Dead.");
					countItemsInterest++;
				}
				if (countItemsInterest > 0) {
					if (countItemsInterest > 1) {
						npcsay(script, player, n, "Those are the items I am interested in Bwana.");
					} else {
						npcsay(script, player, n, "And that's the only item I am interested in.");
					}
					npcsay(script, player, n, "If you want to sell me those items, simply show them to me.");
				} else {
					npcsay(script, player, n, "Sorry Bwana, you have nothing I am interested in.");
				}

			} else if (menu == 1) {
				npcsay(script, player, n, "Sure thing.",
						"Have a nice day Bwana.");
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.YANNI.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (npc.getID() == NpcId.YANNI.id()) {
			switch (ItemId.getById(item.getCatalogId())) {
			case BONE_KEY:
				npcsay(script, player, npc, "Great item, here's 100 Gold for it.");
				// The bone key may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.BONE_KEY.id())) == -1) return;
				give(player, ItemId.COINS.id(), 100);
				player.message("You sell the Bone Key.");
				break;
			case STONE_PLAQUE:
				npcsay(script, player, npc, "Great item, here's 100 Gold for it.");
				// The stone plaque may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.STONE_PLAQUE.id())) == -1) return;
				give(player, ItemId.COINS.id(), 100);
				player.message("You sell the Stone Plaque.");
				break;
			case TATTERED_SCROLL:
				npcsay(script, player, npc, "Great item, here's 100 Gold for it.");
				// The tattered scroll may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.TATTERED_SCROLL.id())) == -1) return;
				give(player, ItemId.COINS.id(), 100);
				player.message("You sell the Tattered Scroll.");
				break;
			case CRUMPLED_SCROLL:
				npcsay(script, player, npc, "Great item, here's 100 Gold for it.");
				// The crumpled scroll may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.CRUMPLED_SCROLL.id())) == -1) return;
				give(player, ItemId.COINS.id(), 100);
				player.message("You sell the crumpled Scroll.");
				break;
			case BERVIRIUS_TOMB_NOTES:
				npcsay(script, player, npc, "Great item, here's 100 Gold for it.");
				// The tomb notes may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.BERVIRIUS_TOMB_NOTES.id())) == -1) return;
				give(player, ItemId.COINS.id(), 100);
				player.message("You sell the Bervirius Tomb Notes.");
				break;
			case LOCATING_CRYSTAL:
				npcsay(script, player, npc, "Great item, here's 500 Gold for it.");
				// The locating crystal may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.LOCATING_CRYSTAL.id())) == -1) return;
				give(player, ItemId.COINS.id(), 500);
				player.message("You sell the Locating Crystal.");
				break;
			case BEADS_OF_THE_DEAD:
				npcsay(script, player, npc, "Great item, here's 1000 Gold for it.");
				// The beads may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.BEADS_OF_THE_DEAD.id())) == -1) return;
				give(player, ItemId.COINS.id(), 1000);
				player.message("You sell Beads of the Dead.");
				break;
			default:
				player.message("Nothing interesting happens");
				break;
			}
		}
	}
}
