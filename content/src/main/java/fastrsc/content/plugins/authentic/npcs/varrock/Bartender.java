package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Bartender implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARTENDER_VARROCK.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "What can I do yer for?");
		String[] options = {};
		if (player.getCache().hasKey("barcrawl") && !player.getCache().hasKey("bartwo")
			&& player.getCarriedItems().hasCatalogID(ItemId.BARCRAWL_CARD.id(), Optional.of(false))) {
			options = new String[]{
				"A glass of your finest ale please",
				"Can you recommend anywhere an adventurer might make his fortune?",
				"Do you know where I can get some good equipment?",
				"I'm doing Alfred Grimhand's barcrawl"};
		} else {
			options = new String[]{
				"A glass of your finest ale please",
				"Can you recommend anywhere an adventurer might make his fortune?",
				"Do you know where I can get some good equipment?"};
		}
		int reply = multi(script, player, n, options);
		if (reply == 0) {
			npcsay(script, player, n, "No problemo", "That'll be 2 coins");
			if (ifheld(player, ItemId.COINS.id(), 2)) {
				player.message("You buy a pint of beer");
				give(player, ItemId.BEER.id(), 1);
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
			} else
				say(script, player, n, "Oh dear. I don't seem to have enough money");
		} else if (reply == 1) {
			npcsay(script, player, n,
				"Ooh I don't know if I should be giving away information",
				"Makes the computer game too easy");
			reply = multi(script, player, n, false, //do not send over
					"Oh ah well",
				"Computer game? What are you talking about?",
				"Just a small clue?");
			if (reply == 0) {
				say(script, player, n, "Oh ah well");
			} else if (reply == 1) {
				say(script, player, n, "Computer game?",
					"What are you talking about?");
				npcsay(script, player, n, "This world around us..",
					"is all a computer game..", "called Runescape");
				say(
				script, 	player,
					n,
					"Nope, still don't understand what you are talking about",
					"What's a computer?");
				npcsay(script, player, n, "It's a sort of magic box thing,",
					"which can do all sorts of different things");
				say(script, player, n, "I give up",
					"You're obviously completely mad!");

			} else if (reply == 2) {
				say(script, player, n, "Just a small clue?");
				npcsay(script, player, n,
					"Go and talk to the bartender at the Jolly Boar Inn",
					"He doesn't seem to mind giving away clues");
			}
		} else if (reply == 2) {
			npcsay(script, player, n, "Well, there's the sword shop across the road,",
				"or there's also all sorts of shops up around the market");
		} else if (reply == 3) {
			npcsay(script, player,
				n,
				"Oh no not another of you guys",
				"These barbarian barcrawls cause too much damage to my bar",
				"You're going to have to pay 50 gold for the Uncle Humphrey's gutrot");
			if (ifheld(player, ItemId.COINS.id(), 50)) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 50));
				player.message("You buy some gutrot");
				delay(script, 2);
				player.message("You drink the gutrot");
				delay(script, 2);
				player.message("your insides feel terrible");
				drinkAle(player);
				player.damage(DataConversions.getRandom(script).nextInt(2) + 1);
				delay(script, 2);
				player.message("The bartender signs your card");
				player.getCache().store("bartwo", true);
				say(script, player, n, "Blearrgh");
			} else
				say(script, player, n, "I don't have 50 coins");
		}
	}

	private void drinkAle(Player player) {
		int[] skillIDs = {Skill.ATTACK.id(), Skill.DEFENSE.id(), Skill.STRENGTH.id(), Skill.SMITHING.id()};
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
			maxStat < 70 ? 7 :
			maxStat < 85 ? 8 : 9;
		currentStat = player.getSkills().getLevel(skillId);
		if (currentStat <= 9) {
			player.getSkills().setLevel(skillId, Math.max(currentStat - reduction, 0));
		}
		else {
			player.getSkills().setLevel(skillId, currentStat - reduction);
		}
	}

}
