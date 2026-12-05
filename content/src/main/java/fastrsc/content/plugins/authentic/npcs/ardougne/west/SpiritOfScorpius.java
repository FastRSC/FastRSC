package fastrsc.content.plugins.authentic.npcs.ardougne.west;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SpiritOfScorpius implements TalkNpcTrigger, UseNpcTrigger, OpLocTrigger {

	public int GRAVE_OF_SCORPIUS = 941;

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SPIRIT_OF_SCORPIUS.id() || n.getID() == NpcId.GHOST_SCORPIUS.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.SPIRIT_OF_SCORPIUS.id()) {
			if (player.getQuestStage(Quests.OBSERVATORY_QUEST) != -1) {
				npcsay(script, player, n, "How dare you disturb me!");
			} else {
				if (player.getCache().hasKey("scorpius_mould")) {
					int option;
					if (config(script).WANT_CUSTOM_QUESTS) {
						option = multi(script, player, n, false, //do not send over
							"I have come to seek a blessing",
							"I need another unholy symbol mould",
							"I have come to kill you",
							"About mould drops");
					} else {
						option = multi(script, player, n, false, //do not send over
							"I have come to seek a blessing",
							"I need another unholy symbol mould",
							"I have come to kill you");
					}

					if (option == 0) {
						say(script, player, n, "I have come to seek a blessing");
						if (player.getCarriedItems().hasCatalogID(ItemId.UNHOLY_SYMBOL_OF_ZAMORAK.id(), Optional.of(false))) {
							npcsay(script, player, n, "I see you have the unholy symbol of our Lord",
								"It is blessed with the Lord Zamorak's power",
								"Come to me when your faith weakens");
						} else if (player.getCarriedItems().hasCatalogID(ItemId.UNBLESSED_UNHOLY_SYMBOL_OF_ZAMORAK.id(), Optional.of(false))) {
							npcsay(script, player, n, "I see you have the unholy symbol of our Lord",
								"I will bless it for you");
							player.message("The ghost mutters in a strange voice");
							// The symbol may be gone by the end of the ghost's line, a deliberate deviation (design §2, U179).
							if (player.getCarriedItems().remove(new Item(ItemId.UNBLESSED_UNHOLY_SYMBOL_OF_ZAMORAK.id())) == -1) return;
							var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.UNHOLY_SYMBOL_OF_ZAMORAK.id()));
							mes(script, "The unholy symbol throbs with power");
							delay(script, 3);
							npcsay(script, player, n, "The symbol of our lord has been blessed with power!",
								"My master calls...");
						} else {
							npcsay(script, player, n, "No blessings will be given to those",
								"Who have no symbol of our Lord's love!");
						}
					} else if (option == 1) {
						say(script, player, n, "I need another mould for the unholy symbol");
						if (player.getCarriedItems().hasCatalogID(ItemId.UNHOLY_SYMBOL_MOULD.id(), Optional.of(false))) {
							npcsay(script, player, n, "One you already have, another is not needed",
								"Leave me be!");
						} else {
							npcsay(script, player, n, "To lose an object is easy to replace",
								"To lose the affections of our lord is impossible to forgive...");
							player.message("The ghost hands you another mould");
							give(player, ItemId.UNHOLY_SYMBOL_MOULD.id(), 1);
						}
					} else if (option == 2) {
						say(script, player, n, "I have come to kill you");
						npcsay(script, player, n, "The might of mortals to me is as the dust is to the sea!");
					} else if (option == 3) {
						say(script, player, n, "About mould drops");
						if (!player.getCache().hasKey("want_unholy_symbol_drops"))
							player.getCache().store("want_unholy_symbol_drops", true);

						boolean wantDrops = player.getCache().getBoolean("want_unholy_symbol_drops");
						final String words = wantDrops ? "are" : "are not";
						npcsay(script, player, n, "I see you " + words + " seeking the unholy symbol.",
							"Do you wish to change your mind?");
						int option2 = multi(script, player, n, "Yes", "No");
						if (option2 == 0) {
							player.getCache().store("want_unholy_symbol_drops", !wantDrops);
							npcsay(script, player, n, "Very well");
						} else {
							npcsay(script, player, n, "How dare you disturb me!");
						}
					}
					return;
				}
				int menu = multi(script, player, n,
					"I seek your wisdom",
					"I have come to kill you");
				if (menu == 0) {
					npcsay(script, player, n, "Indeed, I feel you have beheld the far places in the heavens",
						"My Lord instructs me to help you",
						"Here is a mould to make a token for our Lord",
						"A mould for the unholy symbol of Zamorak");
					player.message("The ghost gives you a casting mould");
					give(player, ItemId.UNHOLY_SYMBOL_MOULD.id(), 1);
					if (!player.getCache().hasKey("scorpius_mould")) {
						player.getCache().store("scorpius_mould", true);
					}
				} else if (menu == 1) {
					npcsay(script, player, n, "The might of mortals to me is as the dust is to the sea!");
				}
			}
		} else if (n.getID() == NpcId.GHOST_SCORPIUS.id()) {
			npcsay(script, player, n, "We are waiting for you");
			n.startCombat(player);
		}
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (item.getCatalogId() == ItemId.CROWN_OF_THE_OCCULT.id()) {
			if (!player.getCache().hasKey("occultcrown")) {
				npcsay(script, player, npc, "I see you have an uncharged crown",
					"Capable of cremating bones to the underground",
					"I will charge it for you");
				player.getCache().set("occultcrown", 0);
			} else {
				npcsay(script, player, npc, "Your crown already holds charges");
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.SPIRIT_OF_SCORPIUS.id() && item.getCatalogId() == ItemId.CROWN_OF_THE_OCCULT.id();
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == GRAVE_OF_SCORPIUS;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == GRAVE_OF_SCORPIUS) {
			player.message("Here lies Scorpius:");
			player.message("Only those who have seen beyond the stars");
			player.message("may seek his counsel");
		}
	}
}
