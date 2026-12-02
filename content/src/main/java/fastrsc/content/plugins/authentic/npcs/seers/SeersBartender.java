package fastrsc.content.plugins.authentic.npcs.seers;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class SeersBartender implements
	TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARTENDER_SEERS.id();
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Good morning, what would you like?");

		ArrayList<String> options = new ArrayList<>();
		options.add("What do you have?");
		options.add("Beer please");
		if (player.getCache().hasKey("barcrawl")
			&& !player.getCache().hasKey("barfive")
			&& player.getCarriedItems().hasCatalogID(ItemId.BARCRAWL_CARD.id(), Optional.of(false))) {
			options.add("I'm doing Alfred Grimhand's barcrawl");
		}
		options.add("I don't really want anything thanks");
		String[] finalOptions = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));

		if (option == 2) {
			if (player.getCache().hasKey("barcrawl")
				&& !player.getCache().hasKey("barfive")
				&& player.getCarriedItems().hasCatalogID(ItemId.BARCRAWL_CARD.id(), Optional.of(false))) {
				npcsay(script, player,
					n,
					"Oh you're a barbarian then",
					"Now which of these was the barrels contained the liverbane ale?",
					"That'll be 18 coins please");
				if (ifheld(player, ItemId.COINS.id(), 18)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 18));
					mes(script, "The bartender gives you a glass of liverbane ale");
					delay(script, 3);
					mes(script, "You gulp it down");
					delay(script, 3);
					mes(script, "The room seems to be swaying");
					delay(script, 3);
					drinkAle(player);
					mes(script, "The bartender scrawls his signiture on your card");
					delay(script, 3);
					player.getCache().store("barfive", true);
				} else {
					say(script, player, n, "Sorry I don't have 18 coins");
				}
			}
		}
		else if (option == 1) {
			beerOrderDialog(script, player, n);
		}
		else if (option == 0) {
			barMenuDialog(script, player, n);
		}
	}

	private void barMenuDialog(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Well we have beer",
			"Or if you want some food, we have our home made stew and meat pies");

		int option = multi(script, player, n,
			"Beer please",
			"I'll try the meat pie",
			"Could I have some stew please",
			"I don't really want anything thanks"
		);

		if (option == 0) {
			beerOrderDialog(script, player, n);
		}
		else if (option == 1) {
			npcsay(script, player, n, "Ok, that'll be 16 gold");
			if (ifheld(player, ItemId.COINS.id(), 16)) {
				player.message("You buy a nice hot meat pie");
				give(player, ItemId.MEAT_PIE.id(), 1);
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 16));
			} else {
				say(script, player, n,
					"Oh dear. I don't seem to have enough money");
			}
		}
		else if (option == 2) {
			npcsay(script, player, n,
				"A bowl of stew, that'll be 20 gold please");
			if (ifheld(player, ItemId.COINS.id(), 20)) {
				player.message("You buy a bowl of home made stew");
				give(player, ItemId.STEW.id(), 1);
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20));
			} else {
				say(script, player, n,
					"Oh dear. I don't seem to have enough money");
			}
		}
	}

	private void beerOrderDialog(Script script, Player player, Npc n) {
		npcsay(script, player, n, "one beer coming up",
			"Ok, that'll be two coins");
		if (ifheld(player, ItemId.COINS.id(), 2)) {
			player.message("You buy a pint of beer");
			give(player, ItemId.BEER.id(), 1);
			var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
		} else {
			say(script, player, n,
				"Oh dear. I don't seem to have enough money");
		}
	}

	private void drinkAle(Player player) {
		int[] skillIDs = {Skill.ATTACK.id(), Skill.DEFENSE.id(), Skill.WOODCUTTING.id(), Skill.FLETCHING.id(), Skill.FIREMAKING.id()};
		for (int i = 0; i < skillIDs.length; i++) {
			setAleEffect(player, skillIDs[i]);
		}
	}

	private void setAleEffect(Player player, int skillId) {
		int reduction, currentStat, maxStat;
		maxStat = player.getSkills().getMaxStat(skillId);
		//estimated
		reduction = maxStat < 15 ? 5 :
			maxStat < 40 ? 6 :
			maxStat < 75 ? 7 : 8;
		currentStat = player.getSkills().getLevel(skillId);
		if (currentStat <= 8) {
			player.getSkills().setLevel(skillId, Math.max(currentStat - reduction, 0));
		}
		else {
			player.getSkills().setLevel(skillId, currentStat - reduction);
		}
	}

}
