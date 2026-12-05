package fastrsc.content.plugins.authentic.itemactions;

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

public class EventPartyChest implements UseLocTrigger {
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		if (obj != player.getWorld().eventChest) {
			return false;
		}

		if (obj.getID() != 257 && obj.getID() != 247) {
			return false;
		}

		// staff_item_partychest off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		if (item.getDef(player.getWorld()).isUntradable() && !(player.isAdmin() && fastrsc.content.api.util.StaffRank.item(player, "partychest"))) {
			return false;
		}

		return true;
	}

	public boolean isWithinChestNotificationRange(Player player, GameObject chest, Point p) {
		return chest.getLocation().getX() + player.getWorld().eventChestRadius * 2 >= p.getX() &&
		chest.getLocation().getX() - player.getWorld().eventChestRadius * 2 <= p.getX() &&
		chest.getLocation().getY() + player.getWorld().eventChestRadius * 2 >= p.getY() &&
		chest.getLocation().getY() - player.getWorld().eventChestRadius * 2 <= p.getY();
	}

	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (player.getCarriedItems().remove(item) <= -1) {
			return;
		}
		if (item.getDef(player.getWorld()).isUntradable()) {
			// Its staff row, a deliberate deviation (design §2, D-staff-audit).
			fastrsc.content.api.util.StaffRank.used(player, "partychest", null, "event", "untradable", item.getCatalogId(), item.getAmount());
		}

		try {
			ActionSender.sendMessage(player, null, MessageType.QUEST, "You place the item into the chest...", 0, null);
			for (Player p : player.getWorld().getPlayers()) {
				if (isWithinChestNotificationRange(player, obj, p.getLocation())) {
					ActionSender.sendMessage(p, null, MessageType.QUEST, player.getStaffName() + "@whi@ just dropped: @gre@" + item.getDef(player.getWorld()).getName() + (item.getAmount() > 1 ? " @whi@(" + DataConversions.numberFormat(item.getAmount()) + ")" : ""), 0, null);
				}
			}
		} catch (Exception e) {}

		player.getWorld().getServer().getGameEventHandler().add(new SingleEvent(player.getWorld(), player, DataConversions.random(script, 1000,5000), "Event Chest Drop Delay") {
			@Override
			public void action() {
				final Random rand = DataConversions.getRandom(Detached.NO_SCRIPT);

				while (true) {
					final Point location = new Point(obj.getLocation().getX() + rand.nextInt(player.getWorld().eventChestRadius), obj.getLocation().getY() + rand.nextInt(player.getWorld().eventChestRadius));
					if ((getOwner().getWorld().getTile(location).traversalMask & 64) != 0) {
						continue;
					}

					getOwner().getWorld().registerItem(new GroundItem(getOwner().getWorld(), item.getCatalogId(), location.getX(), location.getY(), item.getAmount(), null, item.getNoted()));
					break;
				}
			}
		});
	}
}
