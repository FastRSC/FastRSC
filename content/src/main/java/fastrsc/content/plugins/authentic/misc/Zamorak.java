package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.plugins.triggers.*;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Zamorak implements TalkNpcTrigger, TakeObjTrigger, AttackNpcTrigger, PlayerRangeNpcTrigger, SpellNpcTrigger {

	@Override
	public void onTakeObj(Script script, Player owner, GroundItem item) {
		Npc zam = ifnearvisnpc(script, owner, 7, NpcId.MONK_OF_ZAMORAK.id(), NpcId.MONK_OF_ZAMORAK_MACE.id());
		if (zam != null && !zam.inCombat()) {
			NpcInteraction interaction = NpcInteraction.NPC_TALK_TO;
			NpcInteraction.setInteractions(zam, owner, interaction);
			applyCurse(script, owner, zam);
		}
		else {
			var _ = owner.groundItemTake(item);
		}
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem item) {
		return (item.getID() == ItemId.WINE_OF_ZAMORAK.id()
			|| (item.getID() == ItemId.HALF_FULL_WINE_JUG.id()&& player.getConfig().BASED_MAP_DATA <= 28))
			&& item.getX() == 333 && item.getY() == 434;
	}

	@Override
	public boolean blockAttackNpc(Player player, Npc n) {
		return n.getID() == NpcId.MONK_OF_ZAMORAK.id() || n.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id();
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc zamorak) {
		if (zamorak.getID() == NpcId.MONK_OF_ZAMORAK.id() || zamorak.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id()) {
			applyCurse(script, player, zamorak);
		}
	}

	@Override
	public boolean blockSpellNpc(Player player, Npc n) {
		return n.getID() == NpcId.MONK_OF_ZAMORAK.id() || n.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id();
	}

	@Override
	public void onSpellNpc(Script script, Player player, Npc zamorak) {
		if (zamorak.getID() == NpcId.MONK_OF_ZAMORAK.id() || zamorak.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id()) {
			applyCurse(script, player, zamorak);
		}
	}

	@Override
	public boolean blockPlayerRangeNpc(Player player, Npc n) {
		return n.getID() == NpcId.MONK_OF_ZAMORAK.id() || n.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id();
	}

	@Override
	public void onPlayerRangeNpc(Script script, Player player, Npc zamorak) {
		if (zamorak.getID() == NpcId.MONK_OF_ZAMORAK.id() || zamorak.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id()) {
			applyCurse(script, player, zamorak);
		}
	}

	/**
	 * a deliberate deviation (design §2, U220): Jagex's curse, as the recordings show it. The message 3 ticks after the
	 * line, not upstream's 4; attack, strength and defence each lowered by 1 + 6% of the current level, rounded down, in
	 * that order, then Hits damaged by 1 + 6% of the current Hits, where upstream damages Hits first and lowers attack,
	 * defence and strength, each by (its maximum + 20) × 5% rounded up (Zamorak.java:73-93).
	 */
	private void applyCurse(Script script, Player player, Npc zam) {
		zam.getUpdateFlags().setChatMessage(new ChatMessage(zam, "A curse be upon you", player));
		delay(script, 3);
		player.message("You feel slightly weakened");
		int[] stats = {Skill.ATTACK.id(), Skill.STRENGTH.id(), Skill.DEFENSE.id()};
		boolean sendUpdate = player.getClientLimitations().supportsSkillUpdate;
		for(int affectedStat : stats) {
			int level = player.getSkills().getLevel(affectedStat);
			player.getSkills().setLevel(affectedStat, Math.max(0, level - curse(level)), sendUpdate);
		}
		if (!sendUpdate) {
			player.getSkills().sendUpdateAll();
		}
		player.damage(curse(player.getSkills().getLevel(Skill.HITS.id())));
		delay(script);
		zam.setChasing(player);
	}

	/** What the curse takes from a current level of {@code level}: 1 + 6% of it, rounded down. */
	private static int curse(int level) {
		return 1 + level * 6 / 100;
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MONK_OF_ZAMORAK.id() || n.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.MONK_OF_ZAMORAK.id() || n.getID() == NpcId.MONK_OF_ZAMORAK_MACE.id()) {
			if (n.getID() == NpcId.MONK_OF_ZAMORAK.id()) {
				npcsay(script, player, n, "Save your speech for the altar");
			} else {
				npcsay(script, player, n, "Who are you to dare speak to the servants of Zamorak ?");
			}
			n.setChasing(player);
		}
	}
}
