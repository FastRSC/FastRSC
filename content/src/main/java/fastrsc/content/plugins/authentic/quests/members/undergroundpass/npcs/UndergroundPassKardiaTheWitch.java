package fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.plugins.triggers.UseBoundTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassKardiaTheWitch implements OpLocTrigger, OpBoundTrigger, TakeObjTrigger, UseBoundTrigger {

	/**
	 * OBJECT IDs
	 **/
	private static int WITCH_RAILING = 172;
	private static int WITCH_DOOR = 173;
	private static int WITCH_CHEST = 885;

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return obj.getID() == WITCH_RAILING || obj.getID() == WITCH_DOOR;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (obj.getID() == WITCH_RAILING) {
			mes(script, "inside you see Kardia the witch");
			delay(script, 3);
			player.message("her appearence make's you feel quite ill");
		}
		else if (obj.getID() == WITCH_DOOR) {
			if (click == 0) {
				if (player.getCache().hasKey("kardia_cat")) {
					player.message("you open the door");
					doDoor(obj, player);
					mes(script, "and walk through");
					delay(script, 3);
					player.message("the witch is busy talking to the cat");
				} else {
					Npc witch = ifnearvisnpc(script, player, NpcId.KARDIA_THE_WITCH.id(), 5);
					player.message("you reach to open the door");
					if (witch != null) {
						npcsay(script, player, witch, "get away...far away from here");
						delay(script, 2);
						player.message("the witch raises her hands above her");
						displayTeleportBubble(player, player.getX(), player.getY(), true);
						player.damage(((int) getCurrentLevel(player, Skill.HITS.id()) / 5) + 5); // 6 lowest, 25 max.
						npcsay(script, player, witch, "haa haa.. die mortal");
					} else {
						// TODO: find if something happens here authentically
						player.message("but nothing seems to happen");
					}
				}
			} else if (click == 1) {
				if (player.getCarriedItems().hasCatalogID(ItemId.KARDIA_CAT.id(), Optional.of(false)) && !player.getCache().hasKey("kardia_cat")) {
					mes(script, "you place the cat by the door");
					delay(script, 3);
					// The cat may be gone by the end of the wait, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.KARDIA_CAT.id())) == -1) return;
					player.teleport(776, 3535);
					mes(script, "you knock on the door and hide around the corner");
					delay(script, 3);
					player.message("the witch takes the cat inside");
					if (!player.getCache().hasKey("kardia_cat")) {
						player.getCache().store("kardia_cat", true);
					}
				} else if (player.getCache().hasKey("kardia_cat")) {
					mes(script, "there is no reply");
					delay(script, 3);
					player.message("inside you can hear the witch talking to her cat");
				} else {
					mes(script, "you knock on the door");
					delay(script, 3);
					player.message("there is no reply");
				}
			}
		}
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return i.getID() == ItemId.KARDIA_CAT.id() && player.getCarriedItems().hasCatalogID(ItemId.KARDIA_CAT.id(), Optional.of(false));
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		if (i.getID() == ItemId.KARDIA_CAT.id() && player.getCarriedItems().hasCatalogID(ItemId.KARDIA_CAT.id(), Optional.of(false))) {
			mes(script, "it's not very nice to squeeze one cat into a satchel");
			delay(script, 3);
			player.message("...two's just plain cruel!");
		}
	}

	@Override
	public boolean blockUseBound(Player player, GameObject obj, Item item) {
		return obj.getID() == WITCH_DOOR && item.getCatalogId() == ItemId.KARDIA_CAT.id();
	}

	@Override
	public void onUseBound(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == WITCH_DOOR && item.getCatalogId() == ItemId.KARDIA_CAT.id()) {
			if (!player.getCache().hasKey("kardia_cat")) {
				mes(script, "you place the cat by the door");
				delay(script, 3);
				// The cat may be gone by the end of the wait, a deliberate deviation (design §2, U182).
				if (player.getCarriedItems().remove(new Item(ItemId.KARDIA_CAT.id())) == -1) return;
				player.teleport(776, 3535);
				mes(script, "you knock on the door and hide around the corner");
				delay(script, 3);
				player.message("the witch takes the cat inside");
				if (!player.getCache().hasKey("kardia_cat")) {
					player.getCache().store("kardia_cat", true);
				}
			} else {
				mes(script, "the witch is busy playing...");
				delay(script, 3);
				player.message("with her other cat");
			}
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == WITCH_CHEST;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == WITCH_CHEST) {
			mes(script, "you search the chest");
			delay(script, 3);
			if (player.getQuestStage(Quests.UNDERGROUND_PASS) == 6 && !player.getCache().hasKey("doll_of_iban")) {
				player.message("..inside you find a book a wooden doll..");
				player.message("...and two potions");
				give(player, ItemId.A_DOLL_OF_IBAN.id(), 1);
				give(player, ItemId.OLD_JOURNAL.id(), 1);
				give(player, ItemId.FULL_SUPER_ATTACK_POTION.id(), 1);
				give(player, ItemId.FULL_STAT_RESTORATION_POTION.id(), 1);
				if (!player.getCache().hasKey("doll_of_iban")) {
					player.getCache().store("doll_of_iban", true);
				}
			} else {
				player.message("but you find nothing of interest");
			}
		}
	}
}
