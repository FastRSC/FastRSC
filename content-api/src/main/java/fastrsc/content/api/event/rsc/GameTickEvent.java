package fastrsc.content.api.event.rsc;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import java.util.UUID;

/**
 * Upstream's {@code GameTickEvent} (com/openrsc/server/event/rsc/GameTickEvent.java): an engine event, so the
 * engine's store holds it, de-duplicates it by its class and owner and runs it in its owner's slot; its
 * countdown, run and exception handling are the engine's ({@code GameEvent.doRun}, GameTickEvent.java:43-65).
 */
public abstract class GameTickEvent extends fastrsc.server.event.GameEvent {

    private final World world;
    private final Mob owner;
    private String descriptor;
    private final DuplicationStrategy duplicationStrategy;
    private UUID uuid;
    /** A view over an engine event the store does not hold as this object. */
    private final boolean view;
    /**
     * The plugin stream this event was made under, which its draws keep using, or null outside one
     * (reference GameTickEvent.java, {@code pluginContext} from {@code Rng.pluginContext()}).
     */
    private final fastrsc.server.rng.Stream pluginStream;
    /**
     * The player whose script, or whose event, made this one: what it hands over is that player's, and the two sides
     * are saved together (docs/item-integrity.md §14), a deliberate deviation (design §2, D-handovers-saved-together).
     */
    private final fastrsc.server.model.player.Player madeFor = fastrsc.content.runtime.Script.acting();

    /** A view over an event the engine runs, never added to the store. */
    protected GameTickEvent(World world) {
        super(null, fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE, 0);
        this.world = world;
        this.owner = null;
        this.duplicationStrategy = DuplicationStrategy.ALLOW_MULTIPLE;
        this.view = true;
        this.pluginStream = null;
    }

    /** GameTickEvent.java:35-44: the countdown starts at the delay. */
    public GameTickEvent(World world, Mob owner, long ticks, String descriptor, DuplicationStrategy duplicationStrategy) {
        super(owner == null ? null : owner.engineMob(), dedup(duplicationStrategy), ticks);
        this.world = world;
        this.owner = owner;
        this.descriptor = descriptor;
        this.duplicationStrategy = duplicationStrategy;
        this.view = false;
        this.pluginStream = fastrsc.content.runtime.Detached.pluginStream();
    }

    /**
     * GameTickEvent.java:35-44, for a kind the engine makes too: one of exactly {@code kind} is de-duplicated under
     * {@code kindName}, the engine's name for its own.
     */
    protected GameTickEvent(World world, Mob owner, long ticks, String descriptor, DuplicationStrategy duplicationStrategy,
            Class<? extends GameTickEvent> kind, String kindName) {
        super(owner == null ? null : owner.engineMob(), kind, kindName, dedup(duplicationStrategy), ticks);
        this.world = world;
        this.owner = owner;
        this.descriptor = descriptor;
        this.duplicationStrategy = duplicationStrategy;
        this.view = false;
        this.pluginStream = fastrsc.content.runtime.Detached.pluginStream();
    }

    /** {@code doRun}'s {@code run} with the event's streams bound (reference GameTickEvent.java, {@code Rng.enter(rngContext())}). */
    @Override
    protected final void invoke() {
        fastrsc.content.runtime.Script.actingFor(madeFor,
                () -> fastrsc.content.runtime.Detached.drawIn(this::rngStream, pluginStream, this::run));
    }

    /**
     * The stream {@link #run} draws on (reference GameTickEvent.java, {@code rngContext}): the plugin stream it
     * was made under, else {@code event:} and its name, owned by its owner, an NPC's purpose marked
     * {@code @npc} (rng-streams §3).
     */
    private fastrsc.server.rng.Stream rngStream() {
        if (pluginStream != null) {
            return pluginStream;
        }
        String purpose = "event:" + rngName();
        long id = 0;
        if (owner instanceof Npc n) {
            purpose += "@npc";
            id = n.getIndex();
        } else if (owner instanceof Player p) {
            id = p.getUsernameHash();
        }
        return world.engine().streams.stream(purpose, id);
    }

    /** The class's simple name; an anonymous class's descriptor, else its superclass's simple name. */
    private String rngName() {
        String simple = getClass().getSimpleName();
        if (!simple.isEmpty()) {
            return simple;
        }
        return descriptor != null ? descriptor : getClass().getSuperclass().getSimpleName();
    }

    private static fastrsc.server.event.GameEvent.Dedup dedup(DuplicationStrategy s) {
        return fastrsc.server.event.GameEvent.Dedup.valueOf(s.name());
    }

    @Override
    public abstract void run();

    /** GameTickEvent.java:71-73; a view's event is the engine's to stop. */
    @Override
    public void stop() {
        if (view) {
            throw new fastrsc.server.Unreachable("content stops only events it made, and a view of an engine event, here "
                    + getClass().getSimpleName() + ", is never in the store");
        }
        super.stop();
    }

    /** GameTickEvent.java:67-69. */
    public final boolean shouldRun() {
        return running && ticksBeforeRun() <= 0;
    }

    /** GameTickEvent.java:75-77. */
    public boolean isRunning() {
        return running;
    }

    /** GameTickEvent.java:98-100. */
    public final boolean shouldRemove() {
        return !running;
    }

    /** GameTickEvent.java:102-104. */
    public boolean belongsTo(Mob owner2) {
        return owner != null && owner.equals(owner2);
    }

    public Mob getOwner() {
        return owner;
    }

    public boolean hasOwner() {
        return owner != null;
    }

    /** GameTickEvent.java:114-116. */
    protected Player getPlayerOwner() {
        return owner != null && owner.isPlayer() ? (Player) owner : null;
    }

    /** GameTickEvent.java:125-127. */
    public Npc getNpcOwner() {
        return owner != null && owner.isNpc() ? (Npc) owner : null;
    }

    public long getTicksBeforeRun() {
        return ticksBeforeRun();
    }

    public long getDelayTicks() {
        return delayTicks();
    }

    public String getDescriptor() {
        return descriptor;
    }

    protected void setDescriptor(String descriptor) {
        this.descriptor = descriptor;
    }

    public World getWorld() {
        return world;
    }

    public DuplicationStrategy getDuplicationStrategy() {
        return duplicationStrategy;
    }

    /**
     * GameTickEvent.java:42: a version-4 UUID, which upstream draws from {@code SecureRandom} as the event is
     * made; drawn here when first asked for, from the world's own generator ({@code World.randomUUID}).
     */
    public UUID getUUID() {
        if (uuid == null) {
            uuid = world.randomUUID();
        }
        return uuid;
    }

    public int getTimesRan() {
        return timesRan();
    }
}
