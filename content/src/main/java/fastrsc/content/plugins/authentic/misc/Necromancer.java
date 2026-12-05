package fastrsc.content.plugins.authentic.misc;


import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.AttackNpcTrigger;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.PlayerRangeNpcTrigger;
import fastrsc.content.api.plugins.triggers.SpellNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.addnpc;
import static fastrsc.content.api.plugins.Functions.delay;
import static fastrsc.content.api.plugins.Functions.ifnearvisnpc;
import static fastrsc.content.api.plugins.Functions.npcsay;
import fastrsc.content.runtime.Script;

public class Necromancer implements AttackNpcTrigger, KillNpcTrigger, SpellNpcTrigger, TalkNpcTrigger,
	PlayerRangeNpcTrigger {
	private static final int MAX_ZOMBIE_COUNT = 7;
	private static final int ZOMBIE_RADIUS = 10;

	/**
	 * A global zombie counter for all necromancers.
	 * The counter is incremented and a zombie is spawned up to a max total of 7.
	 * When a necromancer is killed the global counter resets.
	 * This enables an authentic bug whereby a player may spawn "infinite" zombies.
	 * <p>
	 * From video description https://www.youtube.com/watch?v=YJX7RJkvYek:
	 * Steps:
	 * 1. Attempt to mage the Necromancer on the first floor 7 times.
	 * 2. Go upstairs without killing any of the zombies.
	 * 3. Kill the Necromancer on the second floor.
	 * 4. Go down stairs and repeat steps 1- 4 until you've spawned 120+ Zombies
	 */
	private int zombieCounter;

	@Override
	public void onAttackNpc(Script script, final Player player, final Npc npc) {
		attackNecromancer(script, player, npc);
	}

	@Override
	public boolean blockAttackNpc(final Player player, final Npc npc) {
		return canBlock(player, npc);
	}

	private boolean canBlock(final Player player, final Npc npc) {
		return isNecromancer(npc) && (canSpawnZombie() || isZombieInRange(player));
	}

	private boolean isNecromancer(final Npc npc) {
		return npc.getID() == NpcId.NECROMANCER.id();
	}

	private boolean isZombieInRange(final Player player) {
		for (final Npc npc : player.getViewArea().getNpcsInView()) {
			if (isZombie(npc) && !npc.isBusy() && player.withinRange(npc, ZOMBIE_RADIUS)) return true;
		}
		return false;
	}

	private boolean isZombie(final Npc npc) {
		return npc.getID() == NpcId.ZOMBIE_INVOKED.id();
	}

	private void attackNecromancer(Script script, final Player player, final Npc necromancer) {
		if (canSpawnZombie()) {
			++zombieCounter;

			npcsay(script, player, necromancer, "I summon the undead to smite you down");

			final Npc zombie = addnpc(necromancer.getWorld(), NpcId.ZOMBIE_INVOKED.id(),
				necromancer.getX(), necromancer.getY());

			delay(script, 3);
			zombie.setChasing(player);
		} else {
			final Npc zombie = ifnearvisnpc(script, player, NpcId.ZOMBIE_INVOKED.id(), ZOMBIE_RADIUS);

			if (zombie == null) return; // This condition should not be true

			npcsay(script, player, zombie, "Raargh");
			zombie.setChasing(player);
		}
	}

	private boolean canSpawnZombie() {
		return zombieCounter < MAX_ZOMBIE_COUNT;
	}

	@Override
	public void onKillNpc(Script script, final Player player, final Npc necromancer) {
		zombieCounter = 0;
		final Npc zombie = addnpc(player.getWorld(), NpcId.ZOMBIE_INVOKED.id(), player.getX(), player.getY());
		zombie.startCombat(player);
	}

	@Override
	public boolean blockKillNpc(final Player player, final Npc npc) {
		return isNecromancer(npc);
	}

	@Override
	public void onSpellNpc(Script script, final Player player, final Npc npc) {
		attackNecromancer(script, player, npc);
	}

	@Override
	public boolean blockSpellNpc(final Player player, final Npc npc) {
		return canBlock(player, npc);
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		player.playerServerMessage(MessageType.QUEST, "Invrigar the necromancer is not interested in talking");
	}

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return isNecromancer(npc);
	}

	@Override
	public void onPlayerRangeNpc(Script script, final Player player, final Npc npc) {
		attackNecromancer(script, player, npc);
	}

	@Override
	public boolean blockPlayerRangeNpc(final Player player, final Npc npc) {
		return canBlock(player, npc);
	}
}
