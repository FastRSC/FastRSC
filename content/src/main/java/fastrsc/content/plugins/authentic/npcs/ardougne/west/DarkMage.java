package fastrsc.content.plugins.authentic.npcs.ardougne.west;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.minigames.CombatOdyssey;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DarkMage implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.DARK_MAGE.id()) {
			if (config(script).WANT_COMBAT_ODYSSEY) {
				int currentTier = CombatOdyssey.getCurrentTier(player);
				if (currentTier == 3 && CombatOdyssey.isTierCompleted(player)) {
					if (CombatOdyssey.biggumMissing(script)) return;
					int newTier = 4;
					CombatOdyssey.assignNewTier(script, player, newTier);
					npcsay(script, player, n, "Why do you interrupt me traveller?");
					say(script, player, n, "Grew sent me here on the next part of Radimus' quest");
					npcsay(script, player, n, "Ah, you're one of those",
						"My brutish associate to the south asked me to give you this",
						"A rather primitive weapon if you ask me");
					CombatOdyssey.giveRewards(script, player, n);
					npcsay(script, player, n, "Now, for the things I'm supposed to send you off to kill");
					npcsay(script, player, n, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
					npcsay(script, player, n, "Afterwards, come back to see me again");
					CombatOdyssey.biggumSay(script, player, "Biggum keeps track, Biggum big help!");
					npcsay(script, player, n, "Begone, and take your green friend with you before I turn him into a newt");
					return;
				} else if (currentTier == 4 && CombatOdyssey.isTierCompleted(player)) {
					if (CombatOdyssey.biggumMissing(script)) return;
					int newTier = 5;
					CombatOdyssey.assignNewTier(script, player, newTier);
					npcsay(script, player, n, "Welcome back traveller",
						"The last thing you need to kill before I send you off is");
					npcsay(script, player, n, player.getWorld().getCombatOdyssey().getTier(newTier).getTasksAndCounts());
					npcsay(script, player, n, "Take these, they might help");
					CombatOdyssey.giveRewards(script, player, n);
					npcsay(script, player, n, "Afterwards, go see Hazelmere the gnome");
					return;
				}
			}
			say(script, player, n, "hello there");
			npcsay(script, player, n, "why do do you interupt me traveller?");
			if (player.getQuestStage(Quests.UNDERGROUND_PASS) != -1) {
				say(script, player, n, "i'm just looking around");
				npcsay(script, player, n, "there's nothing to see here",
					"just despair and death");
				return;
			}
			say(script, player, n, "i just wondered what you're doing?");
			npcsay(script, player, n, "i experiment with dark magic",
				"it's a dangerous craft");
			if (player.getCarriedItems().hasCatalogID(ItemId.STAFF_OF_IBAN_BROKEN.id(), Optional.of(false))) {
				say(script, player, n, "could you fix this staff?");
				player.message("you show the mage your staff of iban");
				npcsay(script, player, n, "almighty zamorak! the staff of iban!");
				say(script, player, n, "can you fix it?");
				npcsay(script, player, n, "this truly is dangerous magic traveller",
					"i can fix it, but it will cost you",
					"the process could kill me");
				say(script, player, n, "how much?");
				npcsay(script, player, n, "200,000 gold pieces, not a penny less");
				int menu = multi(script, player, n,
					"no chance, that's ridiculous",
					"ok then");
				if (menu == 0) {
					npcsay(script, player, n, "fine by me");
				} else if (menu == 1) {
					if (!ifheld(player, ItemId.COINS.id(), 200000)) {
						player.message("you don't have enough money");
						say(script, player, n, "oops, i'm a bit short");
					} else {
						mes(script, "you give the mage 200,000 coins");
						delay(script, 3);
						mes(script, "and the staff of iban");
						delay(script, 3);
						if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 200000),
							new Item(ItemId.STAFF_OF_IBAN_BROKEN.id()))) {
							player.message("the mage fixes the staff and returns it to you");
							give(player, ItemId.STAFF_OF_IBAN.id(), 1);
							say(script, player, n, "thanks mage");
							npcsay(script, player, n, "you be carefull with that thing");
						}
					}
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.DARK_MAGE.id();
	}

}
