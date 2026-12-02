package fastrsc.content.plugins.authentic.npcs.shilo;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Yohnus implements TalkNpcTrigger, OpBoundTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.YOHNUS.id()) {
			say(script, player, n, "Hello");
			npcsay(script, player, n, "Hello Bwana, can I help you in anyway?");
			yohnusChat(script, player, n);
		}
	}

	public boolean fastYohnus(Player player) {
		if (player.getIronMan() == IronmanMode.Ultimate.id()) {
			if (ifheld(player, ItemId.COINS.id(), 20)) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20));
				return true;
			}
		}

		if (player.getBank().countId(ItemId.COINS.id()) >= 20) {
			var _ = player.getBank().remove(ItemId.COINS.id(), 20, false);
			return true;
		}

		return false;
	}

	private void yohnusChat(Script script, Player player, Npc n) {
		boolean fastPayConfig = player.getWorld().getServer().getConfig().FASTER_YOHNUS && !player.getQolOptOut();
		boolean isUltimate = player.getIronMan() == IronmanMode.Ultimate.id();

		ArrayList<String> options = new ArrayList<>();
		// Authentic options
		options.add("Use Furnace - 20 Gold");
		options.add("No thanks!");
		// Custom option
		if (fastPayConfig) {
			if (isUltimate) {
				options.add("Take from Inventory Until Logout");
			} else {
				options.add("Take from Bank Until Logout");
			}
		}

		final String finalOptions[] = new String[options.size()];
		int menu = multi(script, player, n, false, //do not send over
			options.toArray(finalOptions));
		if (menu == 0) {
			if (ifheld(player, ItemId.COINS.id(), 20)) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20));
				npcsay(script, player, n, "Thanks Bwana!",
					"Enjoy the facilities!");
				player.teleport(400, 844);
				player.message("You're shown into the Blacksmiths where you can see a furnace");
			} else {
				npcsay(script, player, n, "Sorry Bwana, it seems that you are short of funds.");
			}
		} else if (menu == 1) {
			say(script, player, n, "No thanks!");
			npcsay(script, player, n, "Very well Bwana, have a nice day.");
		} else if (fastPayConfig && menu == 2) {
			say(script, player, n, "Sure, you can just take it from my " + (isUltimate ? "inventory" : "bank"));
			if (fastYohnus(player)) {
				npcsay(script, player, n, "Thanks Bwana!",
					"Enjoy the facilities!");
				player.teleport(400, 844);
				player.setAttribute("fast_yohnus", true);
			} else {
				npcsay(script, player, n, "Sorry Bwana",
					"You don't have enough coins in your " + (isUltimate ? "inventory" : "bank"));
				player.setAttribute("fast_yohnus", false);
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.YOHNUS.id();
	}

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return obj.getID() == 165;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (obj.getID() == 165) {
			if (player.getY() <= 844) {
				player.teleport(400, 845);
				return;
			}

			// Custom fast pay feature
			boolean fastPayConfig = player.getWorld().getServer().getConfig().FASTER_YOHNUS && !player.getQolOptOut();
			boolean fastPay = (boolean)player.getAttribute("fast_yohnus", false);

			if (fastPayConfig && fastPay) {
				boolean isUltimate = player.getIronMan() == IronmanMode.Ultimate.id();
				if (fastYohnus(player)) {
					player.message("Yohnus takes 20 coins from your " + (isUltimate ? "inventory" : "bank") + " and shows you inside");
					player.teleport(400, 844);
				} else {
					player.message("You don't have enough coins in your " + (isUltimate ? "inventory" : "bank"));
					player.setAttribute("fast_yohnus", false);
				}
				return;
			}

			Npc yohnus = ifnearvisnpc(script, player, NpcId.YOHNUS.id(), 5);
			if (yohnus != null) {
				npcsay(script, player, yohnus, "Sorry but the blacksmiths is closed.",
					"But I can let you use the furnace at the cost",
					"of 20 gold pieces.");
				yohnusChat(script, player, yohnus);
			}
		}
	}
}
