package fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.*;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestViyeldi implements TalkNpcTrigger, TakeObjTrigger, AttackNpcTrigger, SpellNpcTrigger, PlayerRangeNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.VIYELDI.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.VIYELDI.id()) {
			switch (player.getQuestStage(Quests.LEGENDS_QUEST)) {
				case 7:
					mes(script, n, "The headless, spirit of Viyeldi animates and walks towards you.");
					delay(script, 2);
					if (!player.getCache().hasKey("killed_viyeldi")) {
						mes(script, n, "And starts talking to you in a shrill, excited voice...");
						delay(script, 2);
						npcsay(script, player, n, "Beware adventurer, lest thee loses they head in search of source.",
							"Bravery has thee been tested and not found wanting..");
						mes(script, n, "The spirit wavers slightly and then stands proud...");
						delay(script, 2);
						npcsay(script, player, n, "But perilous danger waits for thee,",
							"Tojalon, Senay and Devere makes three,",
							"None hold malice but will test your might,",
							"Pray that you do not lose this fight,",
							"If however, you win this day,",
							"Take heart that see the source you may,",
							"Through dragons eye will you gain new heart,",
							"To see the source and then depart.");
					} else {
						player.message("Viyeldi falls silent...");
						delay(script, 11);
						player.message("...and the clothes slump to the floor.");
						if (n != null)
							n.remove();
					}
					break;
			}
		}
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return i.getID() == ItemId.A_BLUE_WIZARDS_HAT.id() && i.getX() == 426 && i.getY() == 3708;
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		if (i.getID() == ItemId.A_BLUE_WIZARDS_HAT.id() && i.getX() == 426 && i.getY() == 3708) {
			player.teleport(i.getX(), i.getY());
			mes(script, "Your hand passes through the hat as if it wasn't there.");
			delay(script, 2);
			if (player.getQuestStage(Quests.LEGENDS_QUEST) >= 8) {
				return;
			}
			player.teleport(i.getX(), i.getY() - 1);
			mes(script, "Instantly the clothes begin to animate and then walk towards you.");
			delay(script, 2);
			Npc n = ifnearvisnpc(script, player, NpcId.VIYELDI.id(), 3);
			if (n == null)
				n = addnpc(player.getWorld(), NpcId.VIYELDI.id(), i.getX(), i.getY(), 60000);
			if (n != null) {
				n.initializeTalkScript(player);
			}
		}
	}

	@Override
	public boolean blockAttackNpc(Player player, Npc n) {
		return n.getID() == NpcId.VIYELDI.id();
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.VIYELDI.id()) {
			attackViyeldi(script, player, n);
		}
	}

	private void attackViyeldi(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.VIYELDI.id()) {
			if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.DARK_DAGGER.id())) {
				mes(script, n, "Your attack passes straight through Viyeldi.");
				delay(script, 2);
				npcsay(script, player, n, "Take challenge with me is useless for I am impervious to your attack",
					"Take your fight to someone else, and maybe then get back on track.");
			} else {
				var _ = player.getCarriedItems().remove(new Item(ItemId.DARK_DAGGER.id()));
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.GLOWING_DARK_DAGGER.id()));
				mes(script, n, "You thrust the Dark Dagger at Viyeldi...");
				delay(script, 2);
				npcsay(script, player, n, "So, you have fallen for the foul one's trick...");
				mes(script, n, "You hit Viyeldi squarely with the Dagger .");
				delay(script, 2);
				npcsay(script, player, n, "AhhhhhhhhHH! The Pain!");
				mes(script, n, "You see a flash as something travels from Viyeldi into the dagger.");
				delay(script, 2);
				mes(script, n, "The dagger seems to glow as Viyeldi crumpels to the floor.");
				delay(script);
				if (n != null) {
					n.remove();
				}
				if (!player.getCache().hasKey("killed_viyeldi")) {
					player.getCache().store("killed_viyeldi", true);
				}
			}
		}
	}

	@Override
	public boolean blockSpellNpc(Player player, Npc n) {
		return n.getID() == NpcId.VIYELDI.id();
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.VIYELDI.id()) {
			attackViyeldi(script, player, n);
		}
	}

	@Override
	public boolean blockPlayerRangeNpc(Player player, Npc n) {
		return n.getID() == NpcId.VIYELDI.id();
	}

	@Override
	public void onPlayerRangeNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.VIYELDI.id()) {
			attackViyeldi(script, player, n);
		}
	}
}
