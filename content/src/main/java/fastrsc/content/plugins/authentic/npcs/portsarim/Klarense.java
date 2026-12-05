package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Klarense implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (!player.getCache().hasKey("owns_ship")) {
			defaultDialogue(script, player, n);
		} else {
			ownsShipDialogue(script, player, n);
		}
	}

	private void ownsShipDialogue(Script script, final Player player, final Npc n) {
		int choice = multi(script, player, n, new String[]{
			"So would you like to sail this ship to Crandor Isle for me?",
			"So what needs fixing on this ship?",
			"What are you going to do now you don't have a ship?"
		});
		if (choice == 0) {
			npcsay(script, player, n, "No not me, I'm frightened of dragons");
		} else if (choice == 1) {
			npcsay(script, player, n,
				"Well the big gaping hole in the hold is the main problem");
			npcsay(script, player, n, "you'll need a few planks");
			npcsay(script, player, n, "Hammered in with steel nails");
		} else if (choice == 2) {
			npcsay(script, player, n, "Oh I'll be fine");
			npcsay(script, player, n, "I've got work as Port Sarim's first life guard");
		}
	}

	private void defaultDialogue(Script script, final Player player, final Npc n) {
		npcsay(script, player, n,
			"You're interested in a trip on the Lumbridge Lady are you?");
		npcsay(script, player, n,
			"I admit she looks fine, but she isn't seaworthy right now");
		String[] menu = new String[]{
			"Do you know when she will be seaworthy",
			"Ah well, nevermind"
		};

		if (player.getQuestStage(Quests.DRAGON_SLAYER) == 2) {
			menu = new String[]{
				"Do you know when she will be seaworthy",
				"Would you take me to Crandor Isle when it's ready?",
				"I don't suppose I could buy it",
				"Ah well, nevermind"
			};

			int choice = multi(script, player, n, false, //do not send over
				menu);
			if (choice == 0) {
				say(script, player, n, "Do you know when she will be seaworthy?");
			} else if (choice == 1) {
				say(script, player, n, "Would you take me to Crandor Isle when it's ready?");
			} else if (choice == 2) {
				say(script, player, n, "I don't suppose I could buy it");
			} else if (choice == 3) {
				say(script, player, n, "Ah well never mind");
			}
			travel(script, player, n, choice);
		} else {
			int choice = multi(script, player, n, false, //do not send over
				menu);
			if (choice == 0) {
				say(script, player, n, "Do you know when she will be seaworthy?");
				travel(script, player, n, choice);
			} else if (choice == 1) {
				say(script, player, n, "Ah well never mind");
			}
		}
	}

	public void travel(Script script, Player player, Npc n, int option) {
		if (option == 0) {
			npcsay(script, player, n, "No not really",
				"Port Sarim's shipbuilders aren't very efficient",
				"So it could be quite a while"
			);
		} else if (option == 1) {
			npcsay(script, player, n, "Well even if I knew how to get there",
				"I wouldn't like to risk it",
				"Especially after to goin to all the effort of fixing the old girl up"
			);
		} else if (option == 2) {
			npcsay(script, player, n, "I guess you could",
				"I'm sure the work needed to do on it wouldn't be too expensive",
				"How does 2000 gold sound for a price?"
			);
			int choice = multi(script, player, n, "Yep sounds good",
				"I'm not paying that much for a broken boat");
			if (choice == 0) {
				if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 2000) {
					npcsay(script, player, n,
						"Ok she's all yours");
					// The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) < 2000) return;
					player.getCache().store("owns_ship", true);
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2000));
				} else {
					say(script, player, n, "Except I don't have that much money on me");
				}
			} else if (choice == 1) {
				npcsay(script, player, n, "That's Ok, I didn't particularly want to sell anyway");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.KLARENSE.id();
	}

}
