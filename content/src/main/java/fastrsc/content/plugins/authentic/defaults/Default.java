package fastrsc.content.plugins.authentic.defaults;

import fastrsc.content.api.constants.Spells;
import fastrsc.content.api.external.SpellDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.struct.EquipRequest;
import fastrsc.content.api.model.struct.UnequipRequest;
import fastrsc.content.api.plugins.DefaultHandler;
import fastrsc.content.plugins.shared.AttackPlayer;
import fastrsc.content.plugins.shared.DropObject;
import fastrsc.content.api.plugins.triggers.*;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

/**
 * We do not need to block, as everything that is not handled has a default here
 */

public class Default implements DefaultHandler,
	CatGrowthTrigger, CommandTrigger, DropObjTrigger,
	OpInvTrigger, UseObjTrigger, UseInvTrigger, RemoveObjTrigger,
	UseNpcTrigger, UseLocTrigger, UsePlayerTrigger, UseBoundTrigger, WearObjTrigger,
	OpNpcTrigger, OpLocTrigger, TakeObjTrigger, AttackPlayerTrigger, TimedEventTrigger,
	AttackNpcTrigger, PlayerDeathTrigger, KillNpcTrigger, PlayerLoginTrigger,
	PlayerLogoutTrigger, SpellInvTrigger, SpellPlayerTrigger, SpellNpcTrigger,
	SpellLocTrigger, EscapeNpcTrigger, PlayerKilledPlayerTrigger, PlayerRangePlayerTrigger,
	PlayerRangeNpcTrigger, StartupTrigger, TalkNpcTrigger, OpBoundTrigger, WineFermentTrigger {

	public static final DoorAction doors = new DoorAction();
	private static final Ladders ladders = new Ladders();

	@Override
	public void onUseNpc(Script script, final Player player, final Npc npc, final Item item) {
		player.message("Nothing interesting happens");
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return false;
	}

	@Override
	public void onUseLoc(Script script, final Player owner, final GameObject object, final Item item) {
		if (doors.blockInvUseOnWallObject(object, item, owner)) {
			doors.onInvUseOnWallObject(script, object, item, owner);
		} else {
			owner.message("Nothing interesting happens");
			//System.out.println("InvUseOnObject unhandled: item " + item.getID() + " used with object: " + object.getID());
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return false;
	}

	@Override
	public void onOpLoc(Script script, final Player player, final GameObject obj, final String command) {
		if (doors.blockObjectAction(obj, command, player)) {
			doors.onObjectAction(script, obj, command, player);
		} else if (ladders.blockObjectAction(obj, command, player)) {
			ladders.onObjectAction(script, obj, command, player);
		} else {
			player.message("Nothing interesting happens");
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return false;
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		player.message(
			"The " + n.getDef().getName()
				+ " does not appear interested in talking");
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return false;
	}

	@Override
	public void onUseBound(Script script, Player owner, GameObject object, Item item) {
		if (doors.blockInvUseOnWallObject(object, item, owner)) {
			doors.onInvUseOnWallObject(script, object, item, owner);
		} else {
			owner.message("Nothing interesting happens");
		}
	}

	@Override
	public boolean blockUseBound(Player player, GameObject obj, Item item) {
		return false;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (doors.blockWallObjectAction(obj, click, player)) {
			doors.onWallObjectAction(script, obj, click, player);
		} else {
			player.message("Nothing interesting happens");
		}
	}

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return false;
	}

	@Override
	public void onCatGrowth(Script script, Player player) {
		// No default actions
	}

	@Override
	public boolean blockCatGrowth(Player player) {
		return false;
	}

	@Override
	public void onWineFerment(Script script, Player player) {
		// No default actions
	}

	@Override
	public boolean blockWineFerment(Player player) {
		return false;
	}

	@Override
	public void onCommand(Script script, Player player, String cmd, String[] args) {
		// No default actions
	}

	@Override
	public boolean blockCommand(Player player, String cmd, String[] args) {
		return false;
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		// TODO: For runescript compatibility, all of the calls to getCurrentAction/setCurrentAction should be done in the drop handler.

		// Get the amount to drop from our temporary item construct.
		int amountToDrop = item.getAmount();
		DropObject.batchDrop(script, player, item, fromInventory, amountToDrop, amountToDrop, invIndex);
	}

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return false;
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		player.message("Nothing interesting happens");
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return false;
	}

	@Override
	public void onUseObj(Script script, Player player, GroundItem item, Item myItem) {
		player.message("Nothing interesting happens");
	}

	@Override
	public boolean blockUseObj(Player player, GroundItem item, Item myItem) {
		return false;
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		player.message("Nothing interesting happens");
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return false;
	}

	@Override
	public void onUsePlayer(Script script, Player player, Player otherPlayer, Item item) {
		player.message("Nothing interesting happens");
	}

	@Override
	public boolean blockUsePlayer(Player player, Player otherPlayer, Item item) {
		return false;
	}

	@Override
	public void onOpNpc(Script script, Player player, Npc n, String command) {
		// No default actions
	}

	@Override
	public boolean blockOpNpc(Player player, Npc n, String command) {
		return false;
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		player.setLastTileClicked(null);
		var _ = player.groundItemTake(i);
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return false;
	}

	@Override
	public void onAttackPlayer(Script script, Player player, Player affectedMob) {
		if (affectedMob.getLocation().inBounds(220, 107, 224, 111)) { // mage arena block real rsc.
			player.message("Here kolodion protects all from your attack");
			player.face(affectedMob); // TODO: not necessary to do this if the walk handler would do it for us.
			return;
		}

		if (AttackPlayer.attackPrevented(script, player, affectedMob)) {
			return;
		}

		player.startCombat(affectedMob);
		if (config(script).WANT_PARTIES) {
			if (player.getParty() != null) {
				player.getParty().sendParty();
			}
		}
	}

	@Override
	public boolean blockAttackPlayer(Player player, Player affectedMob) {
		return false;
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc affectedmob) {
		player.setLastTileClicked(null);
		player.startCombat(affectedmob);
		if (config(script).WANT_PARTIES) {
			if (player.getParty() != null) {
				player.getParty().sendParty();
			}
		}
	}

	@Override
	public boolean blockAttackNpc(Player player, Npc affectedmob) {
		return false;
	}

	@Override
	public void onPlayerDeath(Script script, Player player) {
		// No default actions
	}

	@Override
	public boolean blockPlayerDeath(Player player) {
		return false;
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		// No default actions
	}

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return false;
	}

	@Override
	public void onPlayerKilledPlayer(Script script, Player killer, Player killed) {
		// No default actions
	}

	@Override
	public boolean blockPlayerKilledPlayer(Player killer, Player killed) {
		return false;
	}

	@Override
	public void onPlayerLogin(Script script, Player player) {
		// No default actions
	}

	@Override
	public boolean blockPlayerLogin(Player player) {
		return false;
	}

	@Override
	public void onPlayerLogout(Script script, Player player) {
		// No default actions
	}

	@Override
	public boolean blockPlayerLogout(Player player) {
		return false;
	}

	@Override
	public void onSpellInv(Script script, Player player, Integer invIndex, Integer itemID, Spells spellEnum) {
		// No default actions
	}

	@Override
	public boolean blockSpellInv(Player player, Integer invIndex, Integer itemID, Spells spellEnum) {
		return false;
	}

	@Override
	public void onSpellPlayer(Script script, Player player, Player affectedPlayer, Spells spellEnum) {
		// No default actions
	}

	@Override
	public boolean blockSpellPlayer(Player player, Player affectedPlayer, Spells spellEnum) {
		return false;
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc n) {
		// No default actions
	}

	@Override
	public boolean blockSpellNpc(Player player, Npc n) {
		return false;
	}

	@Override
	public void onSpellLoc(Script script, Player player, GameObject obj, SpellDef spell) {
		// No default actions
	}

	@Override
	public boolean blockSpellLoc(Player player, GameObject obj, SpellDef spell) {
		return false;
	}

	@Override
	public void onEscapeNpc(Script script, Player player, Npc n) {
		// No default actions
	}

	@Override
	public boolean blockEscapeNpc(Player player, Npc n) {
		return false;
	}

	@Override
	public void onPlayerRangePlayer(Script script, Player player, Player affectedMob) {
		// No default actions
	}

	@Override
	public boolean blockPlayerRangePlayer(Player player, Player affectedMob) {
		return false;
	}

	@Override
	public void onPlayerRangeNpc(Script script, Player player, Npc n) {
		// No default actions
	}

	@Override
	public boolean blockPlayerRangeNpc(Player player, Npc n) {
		return false;
	}

	@Override
	public void onStartup() {
		// No default actions
	}

	@Override
	public boolean blockStartup() {
		return false;
	}

	@Override
	public void onRemoveObj(Script script, Player player, Integer invIndex, UnequipRequest request) {
		var _ = request.player.getCarriedItems().getEquipment().unequipItem(request);
	}

	@Override
	public boolean blockRemoveObj(Player player, Integer invIndex, UnequipRequest request) {
		return false;
	}

	@Override
	public void onWearObj(Script script, Player player, Integer invIndex, EquipRequest request) {
		var _ = request.player.getCarriedItems().getEquipment().equipItem(request);
	}

	@Override
	public boolean blockWearObj(Player player, Integer invIndex, EquipRequest request) {
		return false;
	}

	@Override
	public void onTimedEvent(Script script, Player player) {
		// No default action
	}

	@Override
	public boolean blockTimedEvent(Player player) {
		return false;
	}
}
