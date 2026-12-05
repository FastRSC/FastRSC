package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class WormBrain implements OpBoundTrigger {

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return player.getConfig().WANT_BARTER_WORMBRAINS && obj.getID() == 30
				&& obj.getX() == 283 && obj.getY() == 665;
	}

	@Override
	public void onOpBound(Script script, final Player player, GameObject obj, Integer click) {
		if (config(script).WANT_BARTER_WORMBRAINS && obj.getID() == 30
				&& obj.getX() == 283 && obj.getY() == 665) {
			final Npc n = ifnearvisnpc(script, player, NpcId.WORMBRAIN.id(), 10);
			if (n != null) {
				mes(script, "...you knock on the cell door");
				delay(script, 3);
				npcsay(script, player, n, "Whut you want?");

				ArrayList<String> options = new ArrayList<>();
				if (player.getQuestStage(Quests.DRAGON_SLAYER) >= 2 && !player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_1.id(), Optional.of(false))) {
					options.add("I believe you've got a piece of a map that I need");
				}
				options.add("What are you in for?");
				options.add("Sorry, thought this was a zoo");

				String[] finalOptions = new String[options.size()];
				int option = multi(script, player, n, options.toArray(finalOptions));

				if (option == 0) {
					if (player.getQuestStage(Quests.DRAGON_SLAYER) >= 2 && !player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_1.id(), Optional.of(false))) {
						dragonSlayerConversation(script, player, n);
					}
					else {
						defaultConversation(script, player, n);
					}
				}

				else if (option == 1) {
					if (player.getQuestStage(Quests.DRAGON_SLAYER) >= 2 && !player.getCarriedItems().hasCatalogID(ItemId.MAP_PIECE_1.id(), Optional.of(false))) {
						defaultConversation(script, player, n);
					}
				}
			}
		}
	}

	private void defaultConversation(Script script, Player player, Npc npc) {
		npcsay(script, player, npc, "Me not sure. Me pick some stuff up and take it away");
		say(script, player, npc, "Well, did the stuff belong to you?");
		npcsay(script, player, npc, "Umm...no");
		say(script, player, npc, "Well, that would be why then");
		npcsay(script, player, npc, "Oh, right");
	}

	private void dragonSlayerConversation(Script script, Player player, Npc npc) {
		npcsay(script, player, npc, "So? Why should I be giving it to you? What you do for Wormbrain?");
		int option = multi(script, player, npc,
			"I'm not going to do anything for you. Forget it",
			"I'll let you live. I could just kill you",
			"I suppose I could pay you for the map piece ...",
			"Where did you get the map piece from?"
		);

		if (option ==  0) {
			npcsay(script, player, npc, "Be dat way then");
		}
		else if (option == 1) {
			npcsay(script, player, npc, "Ha! Me in here and you out dere. You not get map piece");
		}
		else if (option == 2) {
			say(script, player, npc, "Say, 500 coins?");
			npcsay(script, player, npc, "Me not stooped, it worth at least 10,000 coins!");
			dragonSlayerPaymentOption(script, player, npc);
		}
		else if (option == 3) {
			npcsay(script, player, npc, "We rob house of stupid wizard. She very old, not put up much fight at all. Hahaha!");
			say(script, player, npc, "Uh ... Hahaha");
			npcsay(script, player, npc, "Her house full of pictures of a city on island and old pictures of people",
				"Me not recognise island",
				"Me find map piece",
				"Me not know what it is, but it in locked box so me figure it important",
				"But, by the time me get box open, other goblins gone",
				"Then me not run fast enough and guards catch me",
				"But now you want map piece so must be special! What do for me to get it?"
			);
		}
	}

	private void dragonSlayerPaymentOption(Script script, Player player, Npc npc) {
		int option = multi(script, player, npc,
			"You must be joking! Forget it",
			"Aright then, 10,000 it is"
		);
		if (option == 0) {
			npcsay(script, player, npc, "Fine, you not get map piece");
		}
		else if (option == 1) {
			if (ifheld(player, ItemId.COINS.id(), 10000)) {
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 10000)) == -1) return;
				player.message("You buy the map piece from Wormbrain");
				npcsay(script, player, npc, "Fank you very much! Now me can bribe da guards, hehehe");
				give(player, ItemId.MAP_PIECE_1.id(), 1);
			} else {
				say(script, player, npc, "Oops, I don't have enough on me");
				npcsay(script, player, npc, "Comes back when you has enough");
			}
		}
	}
}
