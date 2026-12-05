package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Bartender implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARTENDER_PORTSARIM.id();
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		ArrayList<String> options = new ArrayList<>();
		options.add("Could i buy a beer please?");
		if (player.getQuestStage(Quests.GOBLIN_DIPLOMACY) == 0) {
			options.add("Not very busy in here today is it?");
		} else {
			options.add("Have you heard any more rumours in here?");
		}
		if (player.getCache().hasKey("barcrawl") && !player.getCache().hasKey("barsix")
			&& player.getCarriedItems().hasCatalogID(ItemId.BARCRAWL_CARD.id(), Optional.of(false))) {
			options.add("I'm doing Alfred Grimhand's barcrawl");
		}
		String[] finalOptions = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));

		if (option == 0) {
			npcsay(script, player, n, "Sure that will be 2 gold coins please");
			if (ifheld(player, ItemId.COINS.id(), 2)) {
				say(script, player, n, "Ok here you go thanks");
				// The coins may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2)) == -1) return;
				player.message("you buy a pint of beer");
				give(player, ItemId.BEER.id(), 1);
			} else {
				player.message("You dont have enough coins for the beer");
			}
		} else if (option == 1) {
			if (player.getQuestStage(Quests.GOBLIN_DIPLOMACY) == 0) {
				npcsay(script, player,
					n,
					"No it was earlier",
					"There was a guy in here saying the goblins up by the mountain are arguing again",
					"Of all things about the colour of their armour.",
					"Knowing the goblins, it could easily turn into a full blown war",
					"Which wouldn't be good",
					"Goblin wars make such a mess of the countryside");
				say(script, player, n,
					"Well if I have time I'll see if I can go and knock some sense into them");
				player.updateQuestStage(Quests.GOBLIN_DIPLOMACY, 1);
			} else {
				npcsay(script, player, n, "No it hasn't been very busy lately");
			}
		} else if (option == 2) {
			npcsay(script, player, n, "Are you sure you look a bit skinny for that");
			say(script, player, n,
				"Just give me whatever drink I need to drink here");
			npcsay(script, player, n,
				"Ok one black skull ale coming up, 8 coins please");
			if (ifheld(player, ItemId.COINS.id(), 8)) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 8));
				mes(script, "You buy a black skull ale");
				delay(script, 3);
				mes(script, "You drink your black skull ale");
				delay(script, 3);
				mes(script, "Your vision blurs");
				delay(script, 3);
				mes(script, "The bartender signs your card");
				delay(script, 3);
				player.getCache().store("barsix", true);
				say(script, player, n, "hiccup", "hiccup");
			} else {
				say(script, player, n, "I don't have 8 coins with me");
			}
		}
	}
}
