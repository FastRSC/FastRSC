package fastrsc.content.plugins.authentic.npcs.karamja;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class BoatFromKaramja implements TalkNpcTrigger, OpLocTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		int option = multi(script, player, n, "Can I board this ship?",
			"Does Karamja have any unusual customs then?");
		if (option == 0) {
			talkToOfficer(script, player, n);
		} else if (option == 1) {
			npcsay(script, player, n, "I'm not that sort of customs officer");
		}
	}

	public void talkToOfficer(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "You need to be searched before you can board");
		int sub_opt = multi(script, player, n, "Why?",
			"Search away I have nothing to hide",
			"You're not putting your hands on my things");
		if (sub_opt == 0) {
			npcsay(script, player, n,
				"Because Asgarnia has banned the import of intoxicating spirits");
		} else if (sub_opt == 1) {
			if (player.getCarriedItems().hasCatalogID(ItemId.KARAMJA_RUM.id(), Optional.of(false))) {
				npcsay(script, player, n, "Aha trying to smuggle rum are we?");
				mes(script, "The customs officer confiscates your rum");
				delay(script, 3);
				var _ = player.getCarriedItems().remove(new Item(ItemId.KARAMJA_RUM.id()));
			} else {
				npcsay(script, player,
					n,
					"Well you've got some odd stuff, but it's all legal",
					"Now you need to pay a boarding charge of 30 gold");
				int pay_opt = multi(script, player, n, false, "Ok", "Oh, I'll not bother then");
				if (pay_opt == 0) {
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 30)) != -1) {
						say(script, player, n, "Ok");
						mes(script, "You pay 30 gold");
						delay(script, 3);
						mes(script, "You board the ship");
						delay(script, 3);
						teleport(player, 269, 648);
						player.message("The ship arrives at Port Sarim");
					} else { // not enough money
						say(script, player, n,
							"Oh dear I don't seem to have enough money");
					}
				} else if (pay_opt == 1) {
					say(script, player, n, "Oh I'll not bother then");
				}
			}
		} else if (sub_opt == 2) {
			npcsay(script, player, n, "You're not getting on this ship then");
		}
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 161 || (obj.getID() == 162) || (obj.getID() == 163)) {
			if (command.equals("board")) {
				if (player.getY() != 713) {
					return;
				}
				// a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 6 tiles, as the
				// recordings show; upstream's takes the last in view order within 3 (`BoatFromKaramja.java:79`).
				Npc officer = lowestnearvisnpc(script, player, NpcId.CUSTOMS_OFFICER.id(), 6);
				if (officer != null) {
					talkToOfficer(script, player, officer);
				} else {
					player.message("I need to speak to the customs officer before boarding the ship.");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.CUSTOMS_OFFICER.id();
	}

	@Override
	public boolean blockOpLoc(Player arg2, GameObject arg0, String arg1) {
		return (arg0.getID() == 161 && arg0.getLocation().equals(Point.location(326, 710)))
			|| (arg0.getID() == 163 && arg0.getLocation().equals(Point.location(319, 710)))
			|| (arg0.getID() == 162 && arg0.getLocation().equals(Point.location(324, 710)));
	}
}
