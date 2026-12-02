package fastrsc.content.api.event.rsc.handler;

import fastrsc.content.api.event.rsc.GameTickEvent;
import java.util.Collection;
import java.util.List;

/** Upstream's {@code GameEventHandler} (com/openrsc/server/event/rsc/handler/GameEventHandler.java), over the engine's event store. */
public class GameEventHandler {

    private final fastrsc.server.event.EventStore events;

    public GameEventHandler(fastrsc.server.event.EventStore events) {
        this.events = events;
    }

    /**
     * GameEventHandler.java:130-132: into the engine's store, refused as a duplicate of one held. One the SQL pool's work
     * adds is handed over when the work is done ({@code SqlLane}).
     */
    public boolean add(GameTickEvent event) {
        if (fastrsc.server.SqlLane.added(event)) {
            return true;
        }
        return events.add(event);
    }

    private fastrsc.content.api.model.world.World world;

    /** The world whose figures the profiling line reads, which the world hands over as it is made. */
    public void world(fastrsc.content.api.model.world.World world) {
        this.world = world;
    }

    /**
     * GameEventHandler.java:142-241 ({@code ::serverstats}): the tick's figures, then the events by name, the most
     * first, at most 15 in game. Upstream clears its counts at every cleanup right after it counts them (:73-82), so a
     * command, which runs between two cleanups, always lists none and counts 0 events; fastrsc counts the store's events
     * as that cleanup does, a deliberate deviation (design §2, U93, U115). The last tick's time is the engine's own; the phases
     * and events it does not time read 0, as do the packet times. Memory is read after a {@code System.gc()}, as
     * upstream's is.
     */
    public String buildProfilingDebugInformation(boolean forInGame) {
        String newLine = forInGame ? "%" : "\r\n";
        java.util.Map<String, Integer> counts = new java.util.LinkedHashMap<>();
        for (fastrsc.server.event.GameEvent e : events.tracked()) {
            counts.merge(e.name(), 1, Integer::sum);
        }
        int countAllEvents = 0;
        for (int n : counts.values()) {
            countAllEvents += n;
        }
        List<java.util.Map.Entry<String, Integer>> byCount = new java.util.ArrayList<>(counts.entrySet());
        byCount.sort((prev, next) -> Integer.compare(next.getValue(), prev.getValue()));
        StringBuilder s = new StringBuilder();
        if (!forInGame) {
            s.append("========================").append(newLine);
            s.append("===     Events       ===").append(newLine);
            s.append("========================").append(newLine);
        }
        int idx = 0;
        for (java.util.Map.Entry<String, Integer> entry : byCount) {
            if (forInGame && idx++ >= 15) {
                break;
            }
            s.append(entry.getKey()).append(" : 0ms : 0us : ").append(entry.getValue()).append(newLine);
        }
        if (!forInGame) {
            s.append("========================").append(newLine);
            s.append("=== Incoming Packets ===").append(newLine);
            s.append("========================").append(newLine);
        }
        System.gc();
        String totalMemory = fastrsc.content.api.util.rsc.DataConversions.formatBytes(Runtime.getRuntime().totalMemory());
        String freeMemory = fastrsc.content.api.util.rsc.DataConversions.formatBytes(Runtime.getRuntime().freeMemory());
        String usedMemory = fastrsc.content.api.util.rsc.DataConversions.formatBytes(Runtime.getRuntime().totalMemory() - Runtime.getRuntime().freeMemory());
        fastrsc.server.model.GameWorld w = world.engine();
        long tickMs = w.lastTickNanos / 1000000;
        int npcs = 0;
        for (int i = 0; i < w.npcCount; i++) {
            if (w.npcs[i] != null) {
                npcs++;
            }
        }
        String returnString = "Tick: " + world.getServer().getConfig().GAME_TICK + "ms, Server: " + tickMs + "ms 0ms 0ms 0ms" + newLine
                + "Game Updater: 0ms 0ms 0ms 0ms 0ms 0ms 0ms " + newLine
                + "Events: " + countAllEvents + ", NPCs: " + npcs + ", Players: " + world.getPlayers().size() + ", Shops: " + world.getShops().size() + newLine
                + "Threads: " + Thread.activeCount() + ", Total: " + totalMemory + ", Free: " + freeMemory + ", Used: " + usedMemory + newLine
                + s;
        if (!forInGame) {
            w.log(returnString);
        }
        return returnString.substring(0, Math.min(returnString.length(), 1999));
    }

    /**
     * GameEventHandler.java:245-247: the store's events in insertion order. The engine's own events are not
     * content's {@code GameTickEvent}s and are left out; every caller looks only for one of content's types.
     */
    public List<GameTickEvent> getEvents() {
        List<GameTickEvent> out = new java.util.ArrayList<>();
        for (fastrsc.server.event.GameEvent e : events.tracked()) {
            if (e instanceof GameTickEvent t) {
                out.add(t);
            }
        }
        return out;
    }

    /** Whether {@link #getEvents()} holds an instance of {@code type}, a subtype of {@code GameTickEvent}. */
    public boolean hasEventOf(Class<? extends GameTickEvent> type) {
        return events.hasInstanceOf(type);
    }

    /** GameEventHandler.java:249-251: an event of exactly that class. */
    public boolean hasEvent(Class<? extends GameTickEvent> type) {
        return events.hasType(type);
    }

    /** GameEventHandler.java:253-255: the events of exactly that class, in insertion order. */
    public Collection<GameTickEvent> getEvents(Class<? extends GameTickEvent> type) {
        List<GameTickEvent> out = new java.util.ArrayList<>();
        for (fastrsc.server.event.GameEvent e : events.ofType(type)) {
            out.add((GameTickEvent) e);
        }
        return out;
    }

    /**
     * GameEventHandler.java:117-128 at the reference: an {@code ImmediateEvent} (delay 0, no owner), so it
     * runs in the next pass of the event phase. What it throws is logged, as the engine's events do.
     */
    public void submit(Runnable r, String descriptor) {
        events.add(new fastrsc.server.event.WorldEvent(descriptor, 0, r));
    }

    /** GameEventHandler.java:261-263: out of the store at once. */
    public void remove(GameTickEvent event) {
        events.remove(event);
    }
}
