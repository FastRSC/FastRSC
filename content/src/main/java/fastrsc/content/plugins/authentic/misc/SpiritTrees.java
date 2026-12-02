package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SpiritTrees implements OpLocTrigger {

	private static int STRONGHOLD_SPIRIT_TREE = 661;
	private static int TREE_GNOME_VILLAGE_SPIRIT_TREE = 390;
	private static int YOUNG_SPIRIT_TREES = 391;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == YOUNG_SPIRIT_TREES || obj.getID() == TREE_GNOME_VILLAGE_SPIRIT_TREE || obj.getID() == STRONGHOLD_SPIRIT_TREE;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		/** STRONGHOLD SPIRIT TREE
		 *  NOTE: does not teleport you back to tree gnome village unless you have completed Grand Tree quest
		 * **/
		if (obj.getID() == STRONGHOLD_SPIRIT_TREE) {
			if (player.getQuestStage(Quests.GRAND_TREE) == -1) {
				mes(script, "The tree talks in an old tired voice...");
				delay(script, 3);
				mes(script, "@yel@Spirit Tree: You friend of gnome people, you friend of mine");
				delay(script, 3);
				mes(script, "@yel@Spirit Tree: Would you like me to take you somewhere?");
				delay(script, 3);
				int treeMenu = multi(script, player, "No thanks old tree",
					"Where can i go?");
				if (treeMenu == 0) {
					say(script, player, null, "no thanks old tree");
				} else if (treeMenu == 1) {
					say(script, player, null, "where can i go?");
					mes(script, "The tree talks again..");
					delay(script, 3);
					mes(script, "@yel@Spirit Tree: You can travel to the trees");
					delay(script, 3);
					mes(script, "@yel@Spirit Tree: Which are related to myself");
					delay(script, 3);
					int travelMenu = multi(script, player,
						"Battlefield of Khazard",
						"Forest north of Varrock", "the gnome tree village");
					if (travelMenu >= 0 && travelMenu <= 2) {
						mes(script, "You place your hands on the dry tough bark of the spirit tree");
						delay(script, 3);
						mes(script, "and feel a surge of energy run through your veins");
						delay(script, 3);
						breakPlagueSample(player);
						if (travelMenu == 0) player.teleport(629, 629, false);
						else if (travelMenu == 1) player.teleport(161, 453, false);
						else if (travelMenu == 2) player.teleport(656, 694, false);
					}
				}
			} else {
				player.message("the tree doesn't feel like talking");
			}
		}
		/** GRAND SPIRIT TREE - TREE GNOME VILLAGE
		 *  NOTE: may be reached by completing Grand Tree but does not teleport you back there unless you have completed Tree Gnome Village quest
		 *  **/
		else if (obj.getID() == TREE_GNOME_VILLAGE_SPIRIT_TREE) {
			if (player.getQuestStage(Quests.TREE_GNOME_VILLAGE) == -1) {
				mes(script, "The tree talks in an old tired voice...");
				delay(script, 3);
				mes(script, "@yel@Spirit Tree: You friend of gnome people, you friend of mine");
				delay(script, 3);
				mes(script, "@yel@Spirit Tree: Would you like me to take you somewhere?");
				delay(script, 3);
				int treeMenu = multi(script, player, "No thanks old tree",
					"Where can i go?");
				if (treeMenu == 0) {
					say(script, player, null, "no thanks old tree");
				} else if (treeMenu == 1) {
					say(script, player, null, "where can i go?");
					mes(script, "The tree talks again..");
					delay(script, 3);
					mes(script, "@yel@Spirit Tree: You can travel to the trees");
					delay(script, 3);
					mes(script, "@yel@Spirit Tree: Which are related to myself");
					delay(script, 3);
					int travelMenu = multi(script, player,
						"Battlefield of Khazard",
						"Forest north of Varrock", "the gnome stronghold");
					if (travelMenu >= 0 && travelMenu <= 2) {
						mes(script, "You place your hands on the dry tough bark of the spirit tree");
						delay(script, 3);
						mes(script, "and feel a surge of energy run through your veins");
						delay(script, 3);
						breakPlagueSample(player);
						if (travelMenu == 0) player.teleport(629, 629, false);
						else if (travelMenu == 1) player.teleport(161, 453, false);
						else if (travelMenu == 2) player.teleport(703, 487, false);
					}
				}
			} else {
				player.message("The tree doesn't feel like talking");
			}
		}
		/** EDGEVILLE VARROCK tree **/
		/** Battle field of Khazard tree **/
		else if (obj.getID() == YOUNG_SPIRIT_TREES) {
			if (player.getQuestStage(Quests.TREE_GNOME_VILLAGE) == -1) {
				player.message("The young spirit tree talks..");
				mes(script, "@yel@Young Spirit Tree: Hello gnome friend");
				delay(script, 3);
				mes(script, "@yel@Young Spirit Tree: Would you like to travel to the home of the tree gnomes?");
				delay(script, 3);
				int treeMenu = multi(script, player, "No thank you",
					"Yes please");
				if (treeMenu == 0) {
					say(script, player, null, "No thank you");
				} else if (treeMenu == 1) {
					say(script, player, null, "Yes please");
					mes(script, "You place your hands on the dry tough bark of the spirit tree");
					delay(script, 3);
					mes(script, "and feel a surge of energy run through your veins");
					delay(script, 3);
					breakPlagueSample(player);
					player.teleport(658, 695, false);
				}
			} else {
				player.message("The tree doesn't feel like talking");
			}
		}
	}

	private void breakPlagueSample(Player player) {
		if (player.getCarriedItems().hasCatalogID(ItemId.PLAGUE_SAMPLE.id())) {
			player.message("the plague sample is too delicate...");
			player.message("it disintegrates in the crossing");
			while (player.getCarriedItems().getInventory().countId(ItemId.PLAGUE_SAMPLE.id()) > 0) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.PLAGUE_SAMPLE.id()));
			}
		}
	}
}
