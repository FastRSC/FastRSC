package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.plugins.authentic.quests.free.DragonSlayer;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class NedInShip implements
	TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		//2 cases: ned in portsarim side
		//ned in crandor side
		if (player.getCache().hasKey("lumb_lady") && player.getCache().getInt("lumb_lady") == DragonSlayer.CRANDOR) {
			int menu = multi(script, player, n, "Is the ship ready to sail back?",
				"So are you enjoying this exotic island vacation?");

			if (menu == 0) {
				npcsay(script, player, n, "Well when we arrived the ship took a nasty jar from those rocks",
					"We may be stranded");
			} else if (menu == 1) {
				npcsay(script, player, n, "Well it would have been better if I'd bought my sun lotion",
					"Oh and the skeletons which won't let me leave the ship",
					"Probably aren't helping either");
			}
			return;
		} else {
			if (player.getQuestStage(Quests.DRAGON_SLAYER) == 3 || player.getQuestStage(Quests.DRAGON_SLAYER) == -1) {
				npcsay(script, player, n, player.getText("NedInShipHelloAgain"));
				int menu = multi(script, player, n, false, //do not send over
					"Can you take me back to Crandor again",
					"How did you get back?");
				if (menu == 0) {
					say(script, player, n, "Can you take me back to Crandor again?");
					if (player.getCache().hasKey("ship_fixed")) {
						npcsay(script, player, n, "Okie Dokie");
						mes(script, "You feel the ship begin to move");
						delay(script, 3);
						mes(script, "You are out at sea");
						delay(script, 3);
						mes(script, "The ship is sailing");
						delay(script, 3);
						mes(script, "The ship is sailing");
						delay(script, 3);
						mes(script, "You feel a crunch");
						delay(script, 3);
						player.teleport(281, 3472, false);
						player.getCache().remove("ship_fixed");
						npcsay(script, player, n, "Aha we've arrived");
						player.getCache().set("lumb_lady", DragonSlayer.CRANDOR);
					} else {
						npcsay(script, player, n, "Well I would, but the last adventure",
							"Hasn't left this tub in the best of shapes",
							"You'll have to fix it again");
					}
				} else if (menu == 1) {
					say(script, player, n, "How did you get back?");
					npcsay(script, player, n, "I got towed back by a passing friendly whale");
				}
				return;
			} else {
				npcsay(script, player, n, player.getText("NedInShipHelloThere"));
				int opt = multi(script, player, n,
					"So are you going to take me to Crandor Island now then?",
					"So are you still up to sailing this ship?");
				if (opt == 0) {
					npcsay(script, player, n, "Ok show me the map and we'll set sail now");
					boolean gave_map = false;
					if (player.getCarriedItems().hasCatalogID(ItemId.MAP.id(), Optional.of(false))) {
						mes(script, "You give the map to ned");
						delay(script, 3);
						say(script, player, n, "Here it is");
						// The map may be gone by the end of the line, a deliberate deviation (design §2, U182).
						if (player.getCarriedItems().remove(new Item(ItemId.MAP.id())) == -1) return;
						gave_map = true;
					} else if (player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_1.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_2.id(), Optional.of(false))
						&& player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_3.id(), Optional.of(false))) {
						mes(script, "You give the parts of the map to ned");
						delay(script, 3);
						say(script, player, n, "Here it is");
						// The map pieces may be gone by the end of the line, a deliberate deviation (design §2, U182).
						if (!player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_1.id(), Optional.of(false))
							|| !player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_2.id(), Optional.of(false))
							|| !player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_3.id(), Optional.of(false))) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.MAP_PIECE_1.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.MAP_PIECE_2.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.MAP_PIECE_3.id()));
						gave_map = true;
					}
					if (gave_map) {
						player.message("You feel the ship begin to move");
						delay(script, 3);
						player.message("You are out at sea");
						delay(script, 3);
						player.message("The ship is sailing");
						delay(script, 3);
						player.message("The ship is sailing");
						delay(script, 3);
						player.message("You feel a crunch");
						delay(script, 3);
						player.teleport(281, 3472, false);
						player.getCache().remove("ship_fixed");
						npcsay(script, player, n, "Aha we've arrived");
						player.getCache().set("lumb_lady", DragonSlayer.CRANDOR);
						player.updateQuestStage(Quests.DRAGON_SLAYER, 3);
						if (player.getCache().hasKey("dwarven_unlocked")) {
							player.getCache().remove("dwarven_unlocked");
						}
						if (player.getCache().hasKey("melzar_unlocked")) {
							player.getCache().remove("melzar_unlocked");
						}
					}
				} else if (opt == 1) {
					npcsay(script, player, n, "Well I am a tad rusty",
						"I'm sure it'll all come back to me, once I get into action",
						"I hope...");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.NED_BOAT.id();
	}
}
