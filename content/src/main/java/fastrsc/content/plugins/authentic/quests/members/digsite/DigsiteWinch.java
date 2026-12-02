package fastrsc.content.plugins.authentic.quests.members.digsite;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DigsiteWinch implements OpLocTrigger, UseLocTrigger {

	private static final int[] WINCH = {1095, 1053};

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return inArray(obj.getID(), WINCH);
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (inArray(obj.getID(), WINCH)) {
			switch (player.getQuestStage(Quests.DIGSITE)) {
				case -1:
					player.playerServerMessage(MessageType.QUEST, "You find yourself in a cavern...");
					player.teleport(19, 3385);
					break;
				case 0:
				case 1:
				case 2:
				case 3:
				case 4:
				case 5:
				case 6:
					if (obj.getID() == WINCH[0]) {
						if (!player.getCache().hasKey("digsite_winshaft")) {
							this.handleCantUseWinch(script, player, obj);
						} else if (!player.getCache().hasKey("winch_rope_1")) {
							player.playerServerMessage(MessageType.QUEST, "You operate the winch");
							player.message("The bucket descends, but does not reach the bottom");
							say(script, player, null, "Hey I think I could fit down here...", "I need something to help me get all the way down");
						} else {
							if (getCurrentLevel(player, Skill.AGILITY.id()) < 10) {
								player.message("You need an agility level of 10 to do this");
								return;
							}
							mes(script, "You try to climb down the rope");
							delay(script, 3);
							mes(script, "You lower yourself into the shaft");
							delay(script, 3);
							player.incExp(Skill.AGILITY.id(), 20, true);
							player.teleport(26, 3346);
							player.playerServerMessage(MessageType.QUEST, "You find yourself in a cavern...");
						}

					}

					else if (obj.getID() == WINCH[1]) {
						if (!player.getCache().hasKey("digsite_winshaft")) {
							this.handleCantUseWinch(script, player, obj);
						} else if (!player.getCache().hasKey("winch_rope_2")) {
							player.playerServerMessage(MessageType.QUEST, "You operate the winch");
							player.message("The bucket descends, but does not reach the bottom");
							say(script, player, null, "Hey I think I could fit down here...", "I need something to help me get all the way down");
						} else {
							if (getCurrentLevel(player, Skill.AGILITY.id()) < 10) {
								player.message("You need an agility level of 10 to do this");
								return;
							}
							mes(script, "You try to climb down the rope");
							delay(script, 3);
							mes(script, "You lower yourself into the shaft");
							delay(script, 3);
							player.incExp(Skill.AGILITY.id(), 20, true);
							if (player.getQuestStage(Quests.DIGSITE) >= 6) {
								player.teleport(19, 3385);
							} else {
								player.teleport(19, 3337);
							}
							player.playerServerMessage(MessageType.QUEST, "You find yourself in a cavern...");
						}
					}
			}
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return inArray(obj.getID(), WINCH) && item.getCatalogId() == ItemId.ROPE.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (inArray(obj.getID(), WINCH) && item.getCatalogId() == ItemId.ROPE.id()) {
			if (obj.getID() == WINCH[0]) {
				if (player.getCache().hasKey("digsite_winshaft")) {
					if (!player.getCache().hasKey("winch_rope_1")) {
						player.message("You tie the rope to the bucket");
						player.getCache().store("winch_rope_1", true);
						// The trigger's item is still carried at the plugin's first run (design §2, U178).
						var _ = player.getCarriedItems().remove(new Item(ItemId.ROPE.id()));
					} else {
						player.message("There is already a rope tied to this bucket");
					}
				} else {
					say(script, player, null, "Err... I have no idea why I am doing this !");
				}
			}
			else if (obj.getID() == WINCH[1]) {
				if (player.getCache().hasKey("digsite_winshaft")) {
					if (!player.getCache().hasKey("winch_rope_2")) {
						player.message("You tie the rope to the bucket");
						player.getCache().store("winch_rope_2", true);
						// The trigger's item is still carried at the plugin's first run (design §2, U178).
						var _ = player.getCarriedItems().remove(new Item(ItemId.ROPE.id()));
					} else {
						player.message("There is already a rope tied to this bucket");
					}
				} else {
					say(script, player, null, "Err... I have no idea why I am doing this !");
				}
			}
		}
	}

	private void handleCantUseWinch(Script script, Player player, GameObject obj) {
		boolean workmanWasSpawned;

		Npc workman = ifnearvisnpc(script, player, NpcId.WORKMAN.id(), 5);
		if (workman == null) {
			workman = addnpc(player.getWorld(), NpcId.WORKMAN.id(), player.getX(), player.getY(), 60000);
			workmanWasSpawned = true;
		} else {
			workmanWasSpawned = false;
			workman.resetPath();
			workman.teleport(player.getX(), player.getY());
		}
		npcsay(script, player, workman, "Sorry, this area is private");
		workman.teleport(player.getX() + (obj.getID() == WINCH[0] ? +1 : -1), player.getY());
		npcsay(script, player, workman, "The only way you'll get to use these",
			"Is by impressing the expert",
			"Up at the centre",
			"Find something worthwhile...",
			"And he might let you use the winches",
			"Until then, get lost !");
		if (workmanWasSpawned) {
			workman.remove();
		}
	}
}
