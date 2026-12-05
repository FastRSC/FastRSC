package fastrsc.content.api.model.entity;

import fastrsc.content.api.model.world.World;
import fastrsc.content.api.event.rsc.impl.combat.CombatEvent;
import fastrsc.content.api.event.rsc.impl.projectile.RangeEventNpc;
import fastrsc.content.api.model.Skills;
import fastrsc.content.api.model.ViewArea;
import fastrsc.content.api.model.entity.update.UpdateFlags;
import java.util.UUID;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.WalkingQueue;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.runtime.Detached;

/** Upstream's {@code Mob} (com/openrsc/server/model/entity/Mob.java), as ported content reaches it: a stub throws until it is built. */
public abstract class Mob extends Entity {


    private ViewArea viewArea;
    /** The engine's mob this views. */
    protected final fastrsc.server.model.Mob mob;
    private final UpdateFlags updateFlags;

    protected Mob(World world, fastrsc.server.model.Mob engine) {
        super(world, engine.attributes);
        this.mob = engine;
        this.viewArea = new ViewArea(world, engine);
        this.updateFlags = new UpdateFlags(engine);
    }

    public boolean killed;

    /** Mob.java:401-412: towards the entity's tile, unless it is this mob's own. */
    public void face(Entity entity) {
        if (entity != null && entity.getLocation() != null) {
            mob.face(entity.getX(), entity.getY());
        }
    }

    /**
     * Mob.java:479-527: what is possessed set, and a new possession event of this moderator's every tick from the next.
     * Upstream never stops the one before (:486, :524), so the events pile up; each reads what is possessed at each run
     * and steps the moderator to the same tile, and the newest, last in the store's order, decides where the moderator
     * ends a tick. Here the one before runs out the tick it is superseded in, where it is the newest, and then stops, a
     * deliberate deviation (design §2, U117). It follows the possessed mob's next step; a player possessed who leaves is looked for by name each
     * tick, the moderator told once; an NPC possessed that dies ends the possession, the moderator made visible again.
     */
    public void setPossessing(final Mob target) {
        mob.possessing = target.engineMob();
        if (target instanceof Player tp) {
            mob.possessingUsername = tp.getUsername();
        } else {
            mob.possessingUsername = ((Npc) target).getDef().getName();
        }
        if (mob.possessionEvent instanceof PossessionEvent before) {
            before.lastTick = getWorld().engine().tick();
        }
        final Mob self = this;
        PossessionEvent possession = new PossessionEvent(getWorld(), this) {
            public void run() {
                if (getWorld().engine().tick() > lastTick) {
                    stop();
                    return;
                }
                setDelayTicks(1);
                Player moderator = (Player) getOwner();
                Mob possessee = moderator.getPossessing();
                if (possessee == null || possessee.isRemoved()) {
                    if (possessee instanceof Player) {
                        if (!mob.knowsPossesseeLoggedOut) {
                            moderator.message("The body you possessed has left this world, but your spirit still searches for them...");
                            mob.knowsPossesseeLoggedOut = true;
                        }
                        Player targetPlayer = moderator.getWorld().getPlayer(DataConversions.usernameToHash(mob.possessingUsername));
                        if (targetPlayer == null) {
                            return;
                        }
                        moderator.message("Your spirit has found @mag@" + mob.possessingUsername + "@whi@ once again.");
                        mob.knowsPossesseeLoggedOut = false;
                        self.setPossessing(targetPlayer);
                    } else {
                        if (mob.possessingUsername != null) {
                            moderator.message("Your spirit leaves the @mag@" + mob.possessingUsername + "@whi@ as it dies...");
                            moderator.setCacheInvisible(false);
                            self.resetFollowing(false);
                        } else {
                            this.stop();
                        }
                        return;
                    }
                }
                // Mob.java:516-523: a player found again is followed from the tile it left, this tick.
                int curY = moderator.getLocation().getY();
                final Point nextPoint = possessee.getWalkingQueue().getNextMovement();
                moderator.setLocation(nextPoint, false);
                if (Math.abs(nextPoint.getY() - curY) >= 16) {
                    ActionSender.sendWorldInfo(moderator);
                }
            }
        };
        mob.possessionEvent = possession;
        getWorld().getServer().getGameEventHandler().add(possession);
    }

    /** A possession event: one a later possession supersedes runs to the end of {@code lastTick}. */
    private abstract static class PossessionEvent extends GameTickEvent {
        long lastTick = Long.MAX_VALUE;

        PossessionEvent(World world, Mob owner) {
            super(world, owner, 0, "Moderator possessing Mob", DuplicationStrategy.ALLOW_MULTIPLE);
        }
    }

    /**
     * Mob.java:529-589: a player's alone, made invisible; an automatic possession every {@code interval} ticks from the
     * next, of the next player by index ({@code serial}) or of a random one, up to 30 draws, until there is none but itself.
     * It stops then and is cleared, so the player is lain no more; upstream's stays set, so its player stays lain
     * (Mob.java:559, :580, :1016-1018); a deliberate deviation (design §2, U118).
     */
    public void becomeLain(boolean serial, int interval) {
        if (!(this instanceof Player)) {
            return;
        }
        final Player lain = (Player) this;
        lain.setCacheInvisible(true);
        lain.message("@yel@Lain: Hello, Navi.");
        lain.message("@whi@Navi: Hello, Lain.");
        if (mob.lainEvent != null) {
            mob.lainEvent.stop();
        }
        GameTickEvent event;
        if (serial) {
            event = new GameTickEvent(getWorld(), this, 0, "Lain Automatic Possession", DuplicationStrategy.ALLOW_MULTIPLE) {
                public void run() {
                    setDelayTicks(interval);
                    int preferredPid;
                    if (lain.getPossessing() instanceof Player) {
                        preferredPid = lain.getPossessing().getIndex() + 1;
                    } else {
                        preferredPid = 0;
                    }
                    Player targetPlayer = lain.getWorld().getNextPlayer(preferredPid, lain.getIndex());
                    if (targetPlayer == null || targetPlayer.getUsername().equals(lain.getUsername())) {
                        lain.message("You are alone and disconnected, lain.");
                        this.stop();
                        mob.lainEvent = null;
                        return;
                    }
                    lain.setPossessing(targetPlayer);
                }
            };
        } else {
            event = new GameTickEvent(getWorld(), this, 0, "Lain Automatic Possession", DuplicationStrategy.ALLOW_MULTIPLE) {
                public void run() {
                    setDelayTicks(interval);
                    Player targetPlayer = null;
                    int retries = 0;
                    while ((targetPlayer == null || targetPlayer.getUsername().equals(lain.getUsername())) && retries++ < 30) {
                        targetPlayer = this.getWorld().getRandomPlayer(Detached.NO_SCRIPT);
                    }
                    if (targetPlayer == null || targetPlayer.getUsername().equals(lain.getUsername())) {
                        lain.message("Everyone has forgotten you, lain.");
                        this.stop();
                        mob.lainEvent = null;
                        return;
                    }
                    lain.setPossessing(targetPlayer);
                }
            };
        }
        mob.lainEvent = event;
        getWorld().getServer().getGameEventHandler().add(event);
    }

    /** Mob.java:591-596. */
    public void resetLain() {
        if (mob.lainEvent != null) {
            mob.lainEvent.stop();
            mob.lainEvent = null;
        }
    }

    /** Mob.java:663-665: a possession's moderator told its spirit left. */
    public void resetFollowing() {
        resetFollowing(true);
    }

    /** Mob.java:626-661, the engine's ({@code Following.reset}): the follow, the automatic possession and a possession ended. */
    public void resetFollowing(boolean tellLeft) {
        getWorld().handlers().actions().following.reset(mob, tellLeft);
    }

    /** Mob.java:726-822, the engine's combat. */
    public void startCombat(Mob victim) {
        getWorld().handlers().combat().startCombat(mob, victim.mob);
    }

    /**
     * Mob.java:885-891, the engine's ({@code NpcRanging.start}). Content gives one only to an NPC (Admins.java:2594,
     * :2839); a player's {@code resetRange} would never stop it (Player.java:2679-2688).
     */
    public void setRangeEventNpc(RangeEventNpc event) {
        if (!(mob instanceof fastrsc.server.model.Npc n)) {
            throw new fastrsc.server.Unreachable("content gives a range event only to an NPC (Admins.java:2594, :2839)");
        }
        getWorld().handlers().combat().npcRanging.start(n, event);
    }

    /** Mob.java:910-926, the engine's. */
    public void damage(int damage) {
        if (mob instanceof fastrsc.server.model.player.Player p) {
            getWorld().handlers().combat().damage(p, damage);
        } else {
            getWorld().handlers().combat().damage((fastrsc.server.model.Npc) mob, damage);
        }
    }

    /** Mob.java:960-962. */
    public int getLevel(int skillID) {
        return getSkills().getLevel(skillID);
    }

    private UUID uuid;

    /** Mob.java:167, 972-974: one random UUID per mob, made on first use ({@link World#randomUUID}). */
    public UUID getUUID() {
        if (uuid == null) {
            uuid = getWorld().randomUUID();
        }
        return uuid;
    }

    /** Mob.java:976-978. */
    public CombatEvent getCombatEvent() {
        return mob.combatEvent instanceof fastrsc.server.combat.Combat.CombatEvent e ? new CombatEvent(getWorld(), e) : null;
    }

    /**
     * Mob.java:988-990: an NPC's style is a field nothing reads, since its {@code getCombatStyle} is always 0
     * (Npc.java:217-219); a player's is its own ({@code Player.setCombatStyle}).
     */
    public void setCombatStyle(int style) {}

    /** Mob.java:1012-1014. */
    public Mob getPossessing() {
        return mob.possessing == null ? null : getWorld().mob(mob.possessing);
    }

    /** Mob.java:1016-1018: a lain event set, stopped or not. */
    public boolean isLain() {
        return mob.lainEvent != null;
    }

    /** Mob.java:1028-1030: the game time of the last step, a player's the engine's {@code lastMoved}; an NPC's is not kept. */
    public long getLastMoved() {
        if (mob instanceof fastrsc.server.model.player.Player p) {
            return p.lastMoved;
        }
        throw new fastrsc.server.Unreachable("content reads the last move of players only (MagicalPoolCustom.java:27, Moderator.java:825)");
    }

    public UpdateFlags getUpdateFlags() {
        return updateFlags;
    }

    /** The engine's mob this views. */
    public fastrsc.server.model.Mob engineMob() {
        return mob;
    }

    public ViewArea getViewArea() {
        return viewArea;
    }

    /** Mob.java:1095-1097. */
    public boolean inCombat() {
        return mob.inCombat();
    }

    /** Mob.java:1099-1101, the engine's. */
    public boolean isBusy() {
        return mob.busy;
    }

    /** Mob.java:1103-1105, the engine's. */
    public void setBusy(boolean busy) {
        if (!busy && mob instanceof fastrsc.server.model.player.Player p) {
            // A script's own free: another script of the player keeps it (GameWorld.free, D-menu-cancel-keeps-busy).
            getWorld().engine().free(p, 1);
            return;
        }
        mob.busy = busy;
    }

    /** Mob.java:1169-1171: each mob's own, a player's and an NPC's views over the engine's levels. */
    public abstract Skills getSkills();

    /**
     * Mob.java:1177-1179, Skills.java:96-98: {@code Formulae.getCombatlevel} of the maximum levels, not special, the
     * engine's ({@code ViewUpdater.combatLevel}); an NPC's maxima are its {@code maxStatsMob}.
     */
    public int getCombatLevel() {
        if (mob instanceof fastrsc.server.model.player.Player p) {
            return fastrsc.server.view.ViewUpdater.combatLevel(getWorld().engine(), p);
        }
        return fastrsc.server.view.ViewUpdater.combatLevel(getWorld().engine(), ((fastrsc.server.model.Npc) mob).maxLevel);
    }

    /** Mob.java:1189-1191, the engine's. */
    public boolean isUnregistering() {
        if (mob instanceof fastrsc.server.model.player.Player p) {
            return p.unregistering;
        }
        return ((fastrsc.server.model.Npc) mob).unregistering;
    }

    /** Mob.java:992-994. */
    public long getCombatTimer() {
        return mob.combatTimer;
    }

    /** Mob.java:367-372: within the view range, by distance. */
    public boolean withinRange(Entity e) {
        if (e != null) {
            return getLocation().withinRange(e.getLocation(), (getConfig().VIEW_DISTANCE * 8) - 1);
        }
        return false;
    }

    /** Mob.java:414-419. */
    public void face(int x, int y) {
        mob.face(x, y);
    }

    /**
     * Mob.java:667-677 for an NPC (a player's is {@code Player.setLocation}): a move of a tile at most, not a
     * teleport, as a step, any other as a teleport, then the move. The idle clock and the move warning it
     * sets are read only for players (GameStateUpdater.java:120-130).
     */
    public void setLocation(Point point, boolean teleported) {
        fastrsc.server.model.Npc n = (fastrsc.server.model.Npc) mob;
        if (!teleported && Math.abs(n.x - point.getX()) <= 1 && Math.abs(n.y - point.getY()) <= 1) {
            n.hasMoved = true;
        } else {
            n.teleporting = true;
        }
        n.x = point.getX();
        n.y = point.getY();
        getWorld().engine().regions.moved(n);
    }

    /** Mob.java:689-697, the engine's: a player's {@code Walking.walk}, an NPC's {@code Pathing.walk}. */
    public void walk(int x, int y) {
        if (mob instanceof fastrsc.server.model.Npc n) {
            getWorld().handlers().actions().movement.pathing.walk(n, x, y, false);
            return;
        }
        new fastrsc.server.player.Walking(getWorld().engine()).walk((fastrsc.server.model.player.Player) mob, x, y);
    }

    /** Mob.java:699-701: a search 20 tiles deep. */
    public void walkToEntityAStar(int x, int y) {
        walkToEntityAStar(x, y, 20);
    }

    /**
     * Mob.java:703-713: the path reset, then the A* search's path, or, with none found, the straight walk of
     * {@code walkToEntity} (Mob.java:715-721, the engine's).
     */
    public void walkToEntityAStar(int x, int y, int depth) {
        getWalkingQueue().reset();
        final Point mobPos = new Point(this.getX(), this.getY());
        final fastrsc.content.api.model.AStarPathfinder pathFinder = new fastrsc.content.api.model.AStarPathfinder(getWorld(), mobPos,
                new Point(x, y), depth);
        pathFinder.feedPath(new fastrsc.content.api.model.Path(this, fastrsc.content.api.model.Path.PathType.WALK_TO_ENTITY));
        fastrsc.content.api.model.Path newPath = pathFinder.findPath();
        if (newPath == null) {
            getWorld().handlers().actions().movement.walkToEntity(mob, x, y);
        } else {
            getWalkingQueue().setPath(newPath);
        }
    }

    /** Mob.java:824-828, the engine's. */
    public void resetCombatEvent() {
        getWorld().handlers().combat().resetCombatEvent(mob);
    }

    /** Mob.java:928-935, the engine's ({@code Poison.start}): a running poison cured, a new one at the mob's poison damage. */
    public void startPoisonEvent() {
        getWorld().handlers().combat().poison.start(mob);
    }

    /**
     * Entity.java:78-81. Upstream keeps a mob's running poison as its {@code poisonEvent} attribute, set by
     * {@code startPoisonEvent} and removed by {@code cure} (Mob.java:896-935); the engine keeps it on the mob, so the
     * attribute reads as a view of it.
     */
    @Override
    public <T> T getAttribute(String string) {
        return getAttribute(string, null);
    }

    /** Entity.java:83-90, the {@code poisonEvent} attribute as above. */
    @Override
    @SuppressWarnings("unchecked")
    public <T> T getAttribute(String string, T fail) {
        if (POISON_EVENT.equals(string)) {
            return mob.poisonEvent == null ? fail : (T) new fastrsc.content.api.event.rsc.impl.PoisonEvent(getWorld(), mob);
        }
        return super.getAttribute(string, fail);
    }

    /** The attribute upstream keeps a mob's running poison in (Mob.java:933). */
    private static final String POISON_EVENT = "poisonEvent";

    /** Mob.java:996-998, on the game clock as the reference has it (reference Mob.java:996-998). */
    public void setCombatTimer(int delay) {
        mob.combatTimer = getWorld().gameTime() + delay;
    }

    /** Mob.java:1079-1081: the mob's path, the engine's. */
    public WalkingQueue getWalkingQueue() {
        return new WalkingQueue(getWorld(), mob);
    }

    /** Mob.java:1117-1119: the walking queue emptied, as the engine's movement does it. */
    public void resetPath() {
        getWorld().handlers().actions().movement.resetPath(mob);
    }

    /** Mob.java:1048-1050. */
    public int getSprite() {
        return mob.sprite;
    }

    /** Mob.java:1052-1057: marked changed only when it changes. */
    public void setSprite(int x) {
        mob.setSprite(x);
    }

    /** Mob.java:1145-1147: not as a teleport. */
    public void setLocation(Point point) {
        setLocation(point, false);
    }

    /**
     * Mob.java:1193-1195 for an NPC, the engine's flag, which unregisters it at its turn in the NPC phase
     * (GameStateUpdater.java:1309-1312). Content sets it only for an NPC (Santa.java:182); a player's is the logout's own.
     */
    public void setUnregistering(boolean unregistering) {
        if (!(mob instanceof fastrsc.server.model.Npc n)) {
            throw new fastrsc.server.Unreachable("content sets unregistering only for an NPC (Santa.java:182)");
        }
        n.unregistering = unregistering;
    }

    /** Mob.java:1280-1282. */
    public void setNpcInteraction(NpcInteraction interaction) {
        fastrsc.server.model.Npc.Interaction i = interaction == null ? null : fastrsc.server.model.Npc.Interaction.valueOf(interaction.name());
        if (mob instanceof fastrsc.server.model.player.Player p) {
            p.npcInteraction = i;
        } else {
            ((fastrsc.server.model.Npc) mob).npcInteraction = i;
        }
    }

    /** Mob.java:1284-1286. */
    public NpcInteraction getNpcInteraction() {
        fastrsc.server.model.Npc.Interaction i = mob instanceof fastrsc.server.model.player.Player p ? p.npcInteraction
                : ((fastrsc.server.model.Npc) mob).npcInteraction;
        return i == null ? null : NpcInteraction.valueOf(i.name());
    }

    /** Mob.java:896-908, the engine's: the poison stopped and forgotten, a player's "poisoned" key with it. */
    public void cure() {
        fastrsc.server.combat.Poison.cure(mob);
    }
}
