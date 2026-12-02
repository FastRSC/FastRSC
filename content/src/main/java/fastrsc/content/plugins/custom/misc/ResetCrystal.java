package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.Damage;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Iterator;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ResetCrystal implements UseNpcTrigger, UseLocTrigger, OpInvTrigger {

	private static void smiteNpc(Player player, Npc npc) {
		int sceneryOfDestruction = 97; // fire
		int smiteDuration = 1200;
		if (player.getClientLimitations().maxSceneryId >= 1031) {
			sceneryOfDestruction = 1031; // saradomin strike
			smiteDuration = 600;
		}
		GameObject sara = new GameObject(player.getWorld(), npc.getLocation(), sceneryOfDestruction, 0, 0);
		int damage = 9999;
		player.getWorld().registerGameObject(sara);
		player.getWorld().delayedRemoveObject(sara, smiteDuration);
		npc.getUpdateFlags().setDamage(new Damage(npc, damage));
		npc.getSkills().subtractLevel(Skill.HITS.id(), damage);
		if (npc.getSkills().getLevel(Skill.HITS.id()) < 1) {
			if (npc.killed) {
				// visible npc but killed flag is true
				// if ever occurs, reset it for damageNpc to work
				npc.killed = false;
			}
			npc.killedBy(player);
		}
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject gameObject, Item item) {
		player.playerServerMessage(MessageType.QUEST, "Scenery id: " + gameObject.getID());
		int opt = multi(script, player, "Reset scenery", "Cancel");
		if (opt == 0) {
			player.resetScenery(gameObject);
			player.message("The scenery was reset");
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(player, "resetcrystal", null, "reset", "scenery", gameObject.getID(), gameObject.getX(), gameObject.getY());
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject gameObject, Item item) {
		// staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		return player.hasElevatedPriveledges() && fastrsc.content.api.util.StaffRank.item(player, "resetcrystal") && item.getCatalogId() == ItemId.RESETCRYSTAL.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		player.playerServerMessage(MessageType.QUEST, "NPC id: " + npc.getID());
		player.playerServerMessage(MessageType.QUEST, "NPC instance id: " + npc.getIndex());
		player.playerServerMessage(MessageType.QUEST, "NPC UUID: " + npc.getUUID());
		int opt = multi(script, player, "Smite", "Cancel");
		if (opt == 0) {
			smiteNpc(player, npc);
			player.message("The npc was smited");
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(player, "resetcrystal", null, "smite", "npc", npc.getID(), npc.getIndex());
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		// staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		return player.hasElevatedPriveledges() && fastrsc.content.api.util.StaffRank.item(player, "resetcrystal") && item.getCatalogId() == ItemId.RESETCRYSTAL.id();
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		doResetCrystal(script, player, true);
	}

	public static void doResetCrystal(Script script, Player player, boolean isCrystal) {
		// staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		if (!player.hasElevatedPriveledges() || !fastrsc.content.api.util.StaffRank.item(player, "resetcrystal")) {
			player.playerServerMessage(MessageType.QUEST, config(script).BAD_SYNTAX_PREFIX + " Only administrators can use this command");
			return;
		}
		player.playerServerMessage(MessageType.QUEST, "@ora@You can smite or reset scenery to their initial state");
		player.playerServerMessage(MessageType.QUEST, "@ora@Near your view area");
		if (isCrystal) {
			delay(script, 2);
			player.playerServerMessage(MessageType.QUEST, "@ora@To apply the action just for a particular npc or scenery");
			player.playerServerMessage(MessageType.QUEST, "@ora@Use the crystal on them");
		}
		int opt = multi(script, player, "Smite Npcs", "Reset Sceneries", "Cancel");
		if (opt == 0) {
			int smitten = 0;
			for (Iterator<Npc> iter = player.getViewArea().getNpcsInView().iterator(); iter.hasNext();) {
				Npc npc = iter.next();
				smiteNpc(player, npc);
				smitten++;
			}
			player.message("NPCs around view area were smited");
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(player, "resetcrystal", null, "smite", "npcs", "in", "view", smitten);
		} else if (opt == 1) {
			for (Iterator<GameObject> iter = player.getViewArea().getGameObjectsInView().iterator(); iter.hasNext();) {
				GameObject obj = iter.next();
				if (obj.getType() == 0) {
					// only for scenery
					player.resetScenery(obj);
				}
			}
			player.message("Sceneries around view area were reset");
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(player, "resetcrystal", null, "reset", "sceneries", "in", "view");
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		// staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		return player.hasElevatedPriveledges() && fastrsc.content.api.util.StaffRank.item(player, "resetcrystal") && item.getCatalogId() == ItemId.RESETCRYSTAL.id();
	}
}
