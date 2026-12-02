package fastrsc.content.plugins.authentic.itemactions;

import fastrsc.content.api.database.impl.mysql.queries.logging.GenericLog;
import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Random;
import fastrsc.content.runtime.Script;
import fastrsc.content.runtime.Detached;

public class SeersPartyChest implements UseLocTrigger {
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		if(obj.getID() != 18 && obj.getID() != 17) {
			return false;
		}
		if(!obj.getLocation().isInSeersPartyHall()) {
			return false;
		}
		// staff_item_partychest off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		if(item.getDef(player.getWorld()).isUntradable() && !(player.isAdmin() && fastrsc.content.api.util.StaffRank.item(player, "partychest"))) {
			return false;
		}
		return true;
	}

	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if(player.getCarriedItems().remove(item) <= -1) {
			return;
		}
		if (item.getDef(player.getWorld()).isUntradable()) {
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(player, "partychest", null, "seers", "untradable", item.getCatalogId(), item.getAmount());
		}

		ActionSender.sendMessage(player, null, MessageType.QUEST, "You place the item into the chest...", 0, null);
		player.getWorld().getServer().getGameLogger().addQuery(
			new GenericLog(
				player.getWorld(),
				player,
				player.getUsername() + " placed " + item.getDef(player.getWorld()).getName() +
				" x" + DataConversions.numberFormat(item.getAmount()) +
				" into the Seers Party Chest at " + player.getLocation().toString()
			)
		);
		final boolean upstairs = player.getLocation().isInSeersPartyHallUpstairs();
		for (Player p : player.getWorld().getPlayers()) {
			if((upstairs && p.getLocation().isInSeersPartyHallUpstairs()) || (!upstairs && p.getLocation().isInSeersPartyHallDownstairs())) {
				ActionSender.sendMessage(p, null, MessageType.QUEST, player.getStaffName() + "@whi@ just dropped: @gre@" + item.getDef(player.getWorld()).getName() + (item.getAmount() > 1 ? " @whi@(" + DataConversions.numberFormat(item.getAmount()) + ")" : ""), 0, null);
			}
		}

		player.getWorld().getServer().getGameEventHandler().add(new SingleEvent(player.getWorld(), player, DataConversions.random(script, 1000,5000), "Seers Party Hall Drop Delay") {
			@Override
			public void action() {
				final Random rand = DataConversions.getRandom(Detached.NO_SCRIPT);

				while(true) {
					final Point location = upstairs ?
						new Point(rand.nextInt(11) + 490, rand.nextInt(8) + 1408) :
						new Point(rand.nextInt(11) + 490, rand.nextInt(8) + 464);

					if ((getOwner().getWorld().getTile(location).traversalMask & 64) != 0) {
						continue;
					}

					getOwner().getWorld().registerItem(new GroundItem(getOwner().getWorld(), item.getCatalogId(), location.getX(), location.getY(), item.getAmount(), null, item.getNoted()));
					getOwner().getWorld().getServer().getGameLogger().addQuery(
						new GenericLog(
							getOwner().getWorld(),
							player,
							item.getDef(getOwner().getWorld()).getName() + " x" +
								DataConversions.numberFormat(item.getAmount()) +
								" spawned in Seers Party Hall at " + location +
								" (original dropper: " + player.getUsername() + ")"
						)
					);
					break;
				}
			}
		});
	}

}
