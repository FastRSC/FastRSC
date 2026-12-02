package fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.*;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestRanalphDevere implements AttackNpcTrigger, KillNpcTrigger, SpellNpcTrigger, PlayerRangeNpcTrigger,
	EscapeNpcTrigger {

	@Override
	public boolean blockAttackNpc(Player player, Npc n) {
		return n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false)) && !player.getCache().hasKey("cavernous_opening");
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false)) && !player.getCache().hasKey("cavernous_opening")) {
			attackMessage(script, player, n);
		}
	}

	private void attackMessage(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false)) && !player.getCache().hasKey("cavernous_opening")) {
			npcsay(script, player, n, "Upon my honour, I will defend till the end...");
			n.setChasing(player);
			npcsay(script, player, n, "May your aim be true and the best of us win...");
		}
	}

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return (n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCache().hasKey("cavernous_opening"))
				|| (n.getID() == NpcId.RANALPH_DEVERE.id() && player.getQuestStage(Quests.LEGENDS_QUEST) == 8 && player.getCache().hasKey("viyeldi_companions"));
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && player.getQuestStage(Quests.LEGENDS_QUEST) == 8 && player.getCache().hasKey("viyeldi_companions")) {
			n.remove();
			if (player.getCache().hasKey("viyeldi_companions") && player.getCache().getInt("viyeldi_companions") == 3) {
				player.getCache().set("viyeldi_companions", 4);
			}
			mes(script, "A nerve tingling scream echoes around you as you slay the dead Hero.");
			delay(script, 2);
			mes(script, "@yel@Ranalph Devere: Ahhhggggh");
			delay(script, 2);
			mes(script, "@yel@Ranalph Devere:Forever must I live in this torment till this beast is slain...");
			delay(script, 2);
			delay(script);
			LegendsQuestNezikchened.demonFight(script, player);
		}
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCache().hasKey("cavernous_opening")) {
			if (player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false))
				|| player.getCarriedItems().hasCatalogID(ItemId.A_RED_CRYSTAL.id(), Optional.of(false))
				|| player.getCarriedItems().hasCatalogID(ItemId.A_GLOWING_RED_CRYSTAL.id(), Optional.of(false))) {
				npcsay(script, player, n, "A fearsome foe you are, and bettered me once have you done already.");
				player.message("Your opponent is retreating");
				n.remove();
			} else {
				npcsay(script, player, n, "You have proved yourself of the honour..");
				player.resetCombatEvent();
				n.resetCombatEvent();
				player.message("Your opponent is retreating");
				npcsay(script, player, n, "");
				n.remove();
				mes(script, "A piece of crystal forms in midair and falls to the floor.");
				delay(script, 2);
				mes(script, "You place the crystal in your inventory.");
				delay(script, 2);
				give(player, ItemId.A_HUNK_OF_CRYSTAL.id(), 1);
			}
		}
	}

	@Override
	public boolean blockSpellNpc(Player player, Npc n) {
		return n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false)) && !player.getCache().hasKey("cavernous_opening");
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false)) && !player.getCache().hasKey("cavernous_opening")) {
			attackMessage(script, player, n);
		}
	}

	@Override
	public boolean blockPlayerRangeNpc(Player player, Npc n) {
		return n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false)) && !player.getCache().hasKey("cavernous_opening");
	}

	@Override
	public void onPlayerRangeNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && !player.getCarriedItems().hasCatalogID(ItemId.A_HUNK_OF_CRYSTAL.id(), Optional.of(false))) {
			attackMessage(script, player, n);
		}
	}

	@Override
	public boolean blockEscapeNpc(Player player, Npc n) {
		return n.getID() == NpcId.RANALPH_DEVERE.id() && player.getQuestStage(Quests.LEGENDS_QUEST) == 8 && player.getCache().hasKey("viyeldi_companions");
	}

	@Override
	public void onEscapeNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.RANALPH_DEVERE.id() && player.getQuestStage(Quests.LEGENDS_QUEST) == 8 && player.getCache().hasKey("viyeldi_companions")) {
			n.remove();
			mes(script, "As you try to make your escape,");
			delay(script, 2);
			mes(script, "the Viyeldi fighter is recalled by the demon...");
			delay(script, 2);
			mes(script, "@yel@Nezikchened : Ha, ha ha!");
			delay(script, 2);
			mes(script, "@yel@Nezikchened : Run then fetid worm...and never touch my totem again...");
			delay(script, 2);
		}

	}
}
