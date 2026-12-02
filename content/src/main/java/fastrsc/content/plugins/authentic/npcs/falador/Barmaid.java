package fastrsc.content.plugins.authentic.npcs.falador;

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

public final class Barmaid implements
	TalkNpcTrigger {
	private final String notEnoughMoney = "Oh dear. I don't seem to have enough money";

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARMAID.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (player.getCache().hasKey("barcrawl")
			&& !player.getCache().hasKey("barthree")
			&& player.getCarriedItems().hasCatalogID(ItemId.BARCRAWL_CARD.id(), Optional.of(false))) {
			int barCrawlOpt = multi(script, player, n, false, //do not send over
				"Hi what ales are you serving",
				"I'm doing Alfred Grimhand's barcrawl");
			if (barCrawlOpt == 0) {
				NORMAL_ALES(script, player, n);
			} else if (barCrawlOpt == 1) {
				say(script, player, n, "I'm doing Alfred Grimhand's barcrawl");
				npcsay(script, player,
					n,
					"Hehe this'll be fun",
					"You'll be after our off the menu hand of death cocktail then",
					"Lots of expensive parts to the cocktail though",
					"So it will cost you 70 coins");
				if (ifheld(player, ItemId.COINS.id(), 70)) {
					mes(script, "You buy a hand of death cocktail");
					delay(script, 3);
					// The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 70)) == -1) return;
					mes(script, "You drink the cocktail");
					delay(script, 3);
					mes(script, "You stumble around the room");
					delay(script, 3);
					drinkAle(player);
					player.damage(DataConversions.getRandom(script).nextInt(2) + 1);
					mes(script, "The barmaid giggles");
					delay(script, 3);
					mes(script, "The barmaid signs your card");
					delay(script, 3);
					player.getCache().store("barthree", true);
				} else {
					say(script, player, n, "I don't have that much money on me");
				}
			}
		} else {
			NORMAL_ALES(script, player, n);
		}
	}

	private void NORMAL_ALES(Script script, Player player, Npc n) {
		say(script, player, n, "Hi, what ales are you serving?");
		npcsay(script, player,
			n,
			"Well you can either have a nice Asgarnian Ale or a Wizards Mind Bomb",
			"Or a Dwarven Stout");

		String[] options = new String[]{"One Asgarnian Ale please",
			"I'll try the mind bomb", "Can I have a Dwarven Stout?",
			"I don't feel like any of those"};
		int option = multi(script, player, n, options);
		switch (option) {
			case 0:
				npcsay(script, player, n, "That'll be two gold");

				if (ifheld(player, ItemId.COINS.id(), 2)) {
					player.message("You buy an Asgarnian Ale");
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.ASGARNIAN_ALE.id()));
				} else {
					say(script, player, n, notEnoughMoney);
				}
				break;
			case 1:
				npcsay(script, player, n, "That'll be two gold");

				if (ifheld(player, ItemId.COINS.id(), 2)) {
					player.message("You buy a pint of Wizard's Mind Bomb");
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.WIZARDS_MIND_BOMB.id()));
				} else {
					say(script, player, n, notEnoughMoney);
				}
				break;
			case 2:
				npcsay(script, player, n, "That'll be three gold");

				if (ifheld(player, ItemId.COINS.id(), 3)) {
					player.message("You buy a pint of Dwarven Stout");
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 3));
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.DWARVEN_STOUT.id(), 1));
				} else {
					say(script, player, n, notEnoughMoney);
				}
				break;
			case 3:
				break;
		}
	}

	private void drinkAle(Player player) {
		int[] skillIDs = {Skill.ATTACK.id(), Skill.DEFENSE.id(), Skill.RANGED.id(), Skill.FISHING.id()};
		for (int i = 0; i < skillIDs.length; i++) {
			setAleEffect(player, skillIDs[i]);
		}
	}

	private void setAleEffect(Player player, int skillId) {
		int reduction, currentStat, maxStat;
		maxStat = player.getSkills().getMaxStat(skillId);
		//estimated
		reduction = maxStat < 15 ? 5 :
			maxStat < 45 ? 6 :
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
