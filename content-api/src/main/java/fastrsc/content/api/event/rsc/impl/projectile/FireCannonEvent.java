package fastrsc.content.api.event.rsc.impl.projectile;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.container.CarriedItems;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

/**
 * Upstream's {@code FireCannonEvent} (com/openrsc/server/event/rsc/impl/projectile/FireCannonEvent.java):
 * one cannon ball a tick at the first target clockwise from north, up to 20 rounds. The damage draws on
 * (cannon-damage, the player), as the reference scopes it (reference FireCannonEvent.java:84-87,
 * {@code Rng.scope(Streams.CANNON_DAMAGE, player)}).
 */
public class FireCannonEvent extends GameTickEvent {

    private static final int MAX_DISTANCE = 8;
    private static final int MAX_SHOTS = 20;

    private final Player player;
    private final World world;
    private final Comparator<Mob> comparator;
    private Mob targetNpc;
    private int shots;


    /** FireCannonEvent.java:36-41: every tick, one per player. */
    public FireCannonEvent(World world, Player player) {
        super(world, player, 1, "Fire Canon Event", DuplicationStrategy.ONE_PER_MOB);
        this.world = world;
        this.player = player;
        this.comparator = new MobClockwiseComparator(this.player.getX(), this.player.getY());
    }

    /**
     * FireCannonEvent.java:43-94. The targets are the NPCs the player's client was told of, in the order it
     * was told ({@code Player.getLocalNpcs}, Player.java:702-704); the sort is {@code List.sort}'s, stable.
     */
    @Override
    public void run() {
        if (++this.shots >= MAX_SHOTS) {
            this.player.resetCannonEvent();
            return;
        }
        final CarriedItems carriedItems = this.player.getCarriedItems();
        if (!carriedItems.hasCatalogID(ItemId.MULTI_CANNON_BALL.id())) {
            this.player.message("you're out of ammo");
            this.player.resetCannonEvent();
            return;
        }
        this.player.message("searching for targets");
        final List<Npc> validTargets = new ArrayList<>();
        for (fastrsc.server.model.Npc n : this.player.engine().view.npcs()) {
            final Npc npc = world.npc(n);
            if (this.isValidTarget(npc)) {
                validTargets.add(npc);
            }
        }
        if (validTargets.isEmpty()) {
            this.player.message("there are no available creatures to target");
            this.player.resetCannonEvent();
            return;
        }
        if (carriedItems.remove(new Item(ItemId.MULTI_CANNON_BALL.id())) == -1) {
            return;
        }
        validTargets.sort(this.comparator);
        this.targetNpc = validTargets.get(0);
        this.player.face(this.targetNpc);
        final int maxHit = (this.player.getSkills().getMaxStat(Skill.RANGED.id()) / 3) + 2;
        final int damage = world.engine().streams.stream("cannon-damage", this.player.getUsernameHash()).nextInt(maxHit + 1);
        world.handlers().combat().projectiles.fire(this.player.engine(), this.targetNpc.engineMob(), damage, 5, false,
                fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE);
        this.player.playSound("shoot");
    }

    /**
     * FireCannonEvent.java:96-105. Upstream compares the two NPCs' UUIDs by reference: one object per mob
     * (Mob.java), so it is the NPCs' identity.
     */
    private boolean isValidTarget(final Npc npc) {
        final int x = this.player.getX();
        final int y = this.player.getY();
        return (this.targetNpc == null || this.targetNpc != npc)
                && npc.getDef().isAttackable()
                && npc.getSkills().getLevel(Skill.HITS.id()) > 0
                && npc.getLocation().inBounds(x - MAX_DISTANCE, y - MAX_DISTANCE, x + MAX_DISTANCE, y + MAX_DISTANCE)
                && world.handlers().actions().movement.reach.path(this.player.getX(), this.player.getY(), npc.getX(), npc.getY());
    }

    /** FireCannonEvent.java:107-157: clockwise from north around the cannon's tile, nearer first on one bearing. */
    private static final class MobClockwiseComparator implements Comparator<Mob> {
        private final int centerX;
        private final int centerY;

        private MobClockwiseComparator(final int centerX, final int centerY) {
            this.centerX = centerX;
            this.centerY = centerY;
        }

        @Override
        public int compare(final Mob a, final Mob b) {
            final int adx = a.getX() - this.centerX;
            final int ady = a.getY() - this.centerY;
            final int bdx = b.getX() - this.centerX;
            final int bdy = b.getY() - this.centerY;
            if (adx < 0 && bdx >= 0) {
                return -1;
            }
            if (adx >= 0 && bdx < 0) {
                return 1;
            }
            if (adx == 0 && bdx == 0) {
                if (ady >= 0 || bdy >= 0) {
                    return a.getY() - b.getY();
                }
                return b.getY() - a.getY();
            }
            final int det = adx * bdy - bdx * ady;
            if (det < 0) {
                return -1;
            }
            if (det > 0) {
                return 1;
            }
            final int d1 = adx * adx + ady * ady;
            final int d2 = bdx * bdx + bdy * bdy;
            return d1 - d2;
        }
    }
}
