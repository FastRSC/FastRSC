package fastrsc.server.combat;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;

/**
 * A ranged or magic hit in flight: upstream's {@code ProjectileEvent}
 * (event/rsc/impl/projectile/ProjectileEvent.java), the projectile shown the tick it is fired and its
 * damage the next tick of the caster's own.
 */
public final class Projectiles {

    /** {@code ItemId.RING_OF_RECOIL}. */
    private static final int RING_OF_RECOIL = 1314;

    private final Combat combat;
    private final GameWorld world;

    Projectiles(Combat combat) {
        this.combat = combat;
        this.world = combat.world;
    }

    /** The store's de-duplication name of every {@code ProjectileEvent}, the engine's and content's alike. */
    public static final String EVENT_NAME = "ProjectileEvent";

    /**
     * {@code new ProjectileEvent(world, caster, opponent, damage, type)} then its {@code add}
     * (ProjectileEvent.java:25-53): the constructor shows the projectile and, between players, skulls the
     * caster and warns the target whether or not the store takes the event, which it refuses while the
     * caster's last projectile has yet to land. Without {@code chase} an NPC hit and still standing does
     * not turn on the caster. Any mob may cast; an NPC does through content ({@code ::shootme},
     * Admins.java:2555) and its ranging event ({@link NpcRanging}).
     */
    public void fire(Mob caster, Mob opponent, int damage, int type, boolean chase) {
        fire(caster, opponent, damage, type, chase, GameEvent.Dedup.ONE_PER_MOB);
    }

    /**
     * {@code new ProjectileEvent(world, caster, opponent, damage, type, setChasing, duplicationStrategy)}
     * (ProjectileEvent.java:33-53): the cannon's is {@code ALLOW_MULTIPLE} (FireCannonEvent.java:90-91), so
     * a shot lands even while the caster's last is in flight.
     */
    public void fire(Mob caster, Mob opponent, int damage, int type, boolean chase, GameEvent.Dedup dedup) {
        launch(caster, opponent, type);
        world.events.add(new ProjectileEvent(caster, opponent, damage, type, chase, dedup));
    }

    /**
     * The constructor's part of a {@code ProjectileEvent} (ProjectileEvent.java:39-53), and of the
     * {@code CustomProjectileEvent} built on it: the projectile shown, and from a player at a player the
     * skull, out of a duel, and the warning.
     */
    public void launch(Mob caster, Mob opponent, int type) {
        show(caster, opponent, type);
        if (caster instanceof Player cp && opponent instanceof Player target) {
            if (!cp.duel.active) {
                fastrsc.server.player.Skulls.setSkulledOn(world, cp, target);
            }
            Combat.message(target, "Warning! " + cp.username + " is shooting at you!");
        }
    }

    /** {@code sendProjectile} (ProjectileEvent.java:55-58, BenignProjectileEvent.java:30-33): the caster's projectile this tick. */
    public static void show(Mob caster, Mob opponent, int type) {
        caster.projectile = new Mob.Projectile(opponent, type);
    }

    /**
     * {@code ProjectileEvent.action} (ProjectileEvent.java:59-75): in range of 15, the damage, then a player
     * target's ring of recoil, or with hits left its ring of life.
     */
    public void land(Mob caster, Mob opponent, int damage, int type, boolean chase) {
        if (!caster.withinRange(opponent, 15)) {
            return;
        }
        damage = projectileDamage(caster, opponent, damage, type, chase);
        if (opponent instanceof Player target) {
            if (combat.gearEquipped(target, RING_OF_RECOIL)) {
                recoil(caster, target, damage, type);
            } else if (Combat.hits(target) > 0) {
                combat.checkRingOfLife(target, caster);
            }
        }
    }

    /**
     * A {@code CustomProjectileEvent} (CustomProjectileEvent.java): a spell's projectile of no damage, shown
     * and warned of as any, whose landing runs the spell's own effect at any range, then turns an NPC on
     * the caster as a hit does. {@code name} is the event's class, upstream's anonymous one per cast site,
     * which the store de-duplicates by.
     */
    public void fireEffect(Player caster, Mob opponent, String name, int type, boolean chase, Runnable effect) {
        launch(caster, opponent, type);
        world.events.add(new GameEvent(caster, name, GameEvent.Dedup.ONE_PER_MOB, 1) {
            @Override
            protected void run() {
                effect.run();
                chaseAfterEffect(caster, opponent, chase);
                stop();
            }
        });
    }

    /**
     * {@code CustomProjectileEvent.action}'s end (CustomProjectileEvent.java:19-30): an NPC a player's effect landed on
     * turns on the player unless it already chases or fights, or has run away.
     */
    public void chaseAfterEffect(Mob caster, Mob opponent, boolean chase) {
        if (opponent instanceof Npc n && caster instanceof Player p && n.state != fastrsc.server.npc.NpcAi.State.AGGRO
                && !n.inCombat() && n.combatState != Mob.CombatState.RUNNING && chase) {
            n.state = fastrsc.server.npc.NpcAi.State.AGGRO;
            n.target = p;
        }
    }

    /** {@code ProjectileEvent}: a {@code SingleTickEvent} of one tick, one per caster unless its strategy allows more. */
    private final class ProjectileEvent extends GameEvent {

        private final Mob caster;
        private final Mob opponent;
        private final int damage;
        private final int type;
        private final boolean chase;

        ProjectileEvent(Mob caster, Mob opponent, int damage, int type, boolean chase, Dedup dedup) {
            super(caster, EVENT_NAME, dedup, 1);
            this.caster = caster;
            this.opponent = opponent;
            this.damage = damage;
            this.type = type;
            this.chase = chase;
        }

        /** {@code action}, then {@code SingleTickEvent.run}'s stop (SingleTickEvent.java:20-24). */
        @Override
        protected void run() {
            land(caster, opponent, damage, type, chase);
            stop();
        }
    }

    /**
     * {@code recoilDamage} (ProjectileEvent.java:77-108): the melee ring's share and count, the hits taken
     * from the caster straight, with no combat round; its death is the caster killed by the wearer, and a
     * player caster left standing has its ring of life tried.
     */
    private void recoil(Mob caster, Player wearer, int damage, int type) {
        int reflected = damage / 10 + (damage > 0 ? 1 : 0);
        if (reflected == 0) {
            return;
        }
        int limit = world.config.game().ringOfRecoilLimit();
        if (wearer.cache.containsKey("ringofrecoil")) {
            int sent = wearer.cacheInt("ringofrecoil", 0);
            if (limit - sent <= reflected) {
                reflected = limit - sent;
                wearer.cache.remove("ringofrecoil");
                combat.shatter.accept(wearer, RING_OF_RECOIL);
            } else {
                wearer.cache.put("ringofrecoil", sent + reflected);
            }
        } else {
            wearer.cache.put("ringofrecoil", reflected);
            Combat.message(wearer, "You start a new ring of recoil");
        }
        Combat.subtractHits(caster, reflected);
        caster.damageUpdate = reflected;
        if (Combat.hits(caster) <= 0) {
            if (type == 2 || type == 5) {
                wearer.resetRange();
            }
            combat.deaths.killed(caster, wearer);
        } else if (caster instanceof Player cp) {
            combat.checkRingOfLife(cp, wearer);
        }
    }

    /**
     * {@code projectileDamage} (ProjectileEvent.java:111-177): the damage the recoil reads back, clamped to the hits
     * an NPC had when a player's magic or ranged hit it.
     */
    private int projectileDamage(Mob caster, Mob opponent, int damage, int type, boolean chase) {
        if (caster instanceof Player && opponent.removed && type == 2) {
            caster.resetRange();
        }
        int lastHits = Combat.hits(opponent);
        Combat.subtractHits(opponent, damage);
        opponent.damageUpdate = damage;
        if (caster instanceof Player cp && opponent instanceof Npc n) {
            if (type == 1 || type == 4) {
                damage = Math.min(damage, lastHits);
                n.addMageDamage(cp.usernameHash, damage);
            } else if (type == 2 || type == 5) {
                damage = Math.min(damage, lastHits);
                n.addRangeDamage(cp.usernameHash, damage);
            }
        }
        if (opponent instanceof Player target) {
            target.send(new Outbound.Stat(Combat.HITS, target.level[Combat.HITS], target.maxLevel[Combat.HITS], target.xp[Combat.HITS]));
            fastrsc.server.player.Parties.update(world, target);
        }
        if (Combat.hits(opponent) <= 0) {
            if (caster instanceof Player && (type == 2 || type == 5)) {
                caster.resetRange();
            }
            combat.deaths.killed(opponent, caster);
        } else if (opponent instanceof Npc n && caster instanceof Player p && n.state != fastrsc.server.npc.NpcAi.State.AGGRO
                && !n.inCombat() && n.combatState != Mob.CombatState.RUNNING && chase) {
            // Npc.setChasing: NpcBehavior.setChasing (NpcBehavior.java:426-429).
            n.state = fastrsc.server.npc.NpcAi.State.AGGRO;
            n.target = p;
        }
        return damage;
    }
}
