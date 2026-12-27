package fastrsc.server.net;

import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.HostedMemory;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import tools.jackson.databind.JsonNode;

/**
 * The website's asks of a user's kept memory, shown or edited (docs/hosted-engine.md §10.1), each taken to whoever owns
 * the store then: a seat's fleet, which takes it at its next tick and changes the store live; a seat let go of, whose
 * copy here the engine changes and its next save writes; or the rows, read, changed by an engine with no seat and
 * written back by compare-and-write, again on a race, the user guarded so that no bot of theirs loads them meanwhile. A
 * store passing between owners (a bot logging in, a save being stored) is looked at again until it settles. An edit is
 * made to the store as it is then, whatever was read before: the later of it and a script's write stands. The JVM writes
 * the rows; the engine renders, edits and checks the stores.
 */
final class HostedMemoryAsks implements MapLinks.Memory {

    /** The most asks waiting on the engine or the rows at once. */
    static final int MOST = 64;
    /** How long an ask waits for its answer. */
    static final long WAIT_MS = 4_000;
    /** How long an ask waits for its store's owner to settle: within {@link #WAIT_MS}, with time left for a row's edit. */
    static final long SETTLE_MS = 3_000;
    /** Between looks at a store settling. */
    static final long AGAIN_MS = 50;
    static final int EDITS_MOST = 256;
    static final int EDIT_BYTES = 60_000;

    private static final byte[] NONE = new byte[0];

    private record Ask(long id, long user, int op, int store, int world, long characterId, String character, byte[] edits) {}

    /** Where an ask's engine ask went. */
    private enum Route {
        FLEET,
        COPY,
        ROW
    }

    /** An ask on its way: answered once, by the engine, the rows or the time-out. Guarded by the asks. */
    private static final class Pending {
        final Ask ask;
        final Consumer<String> answer;
        final long settleBy;
        Route route;
        /** A copy's, and what it held when asked of. */
        EngineWorld.Copy copy;
        long mark;
        /** The rows as read. */
        HostedMemory.Loaded rows;
        /** Whether it holds its user's guard; whether its rows are being read or its edit written. */
        boolean guarded;
        boolean reading;
        boolean writing;
        boolean answered;

        Pending(Ask ask, Consumer<String> answer, long settleBy) {
            this.ask = ask;
            this.answer = answer;
            this.settleBy = settleBy;
        }
    }

    private final EngineLinks hub;
    /** The asks waiting, by their number on the engine's link. Guarded by this. */
    private final Map<Integer, Pending> pending = new HashMap<>();
    private int next;
    private volatile CharacterStore rows;
    /**
     * Where a store settling is looked at again, made with the first ask: the JVM's world in the browser's sandbox, which
     * takes no asks, has no delayed executor.
     */
    private volatile java.util.concurrent.Executor later;

    HostedMemoryAsks(EngineLinks hub) {
        this.hub = hub;
    }

    /** Where the rows are read and written: the first given stands. */
    synchronized void rows(CharacterStore store) {
        if (rows == null) {
            rows = store;
        }
    }

    @Override
    public void ask(JsonNode msg, Consumer<String> answer) {
        long id = msg.path("id").asLong(0);
        Ask a;
        try {
            a = parse(msg, id);
        } catch (IllegalArgumentException e) {
            answer.accept(outcome(id, "refused", e.getMessage()));
            return;
        }
        int number;
        synchronized (this) {
            if (pending.size() >= MOST) {
                answer.accept(outcome(id, "unavailable", "too many asks: try again shortly"));
                return;
            }
            do {
                number = ++next;
            } while (number == 0 || pending.containsKey(number));
            pending.put(number, new Pending(a, answer, System.nanoTime() + SETTLE_MS * 1_000_000));
        }
        int n = number;
        if (later == null) {
            later = CompletableFuture.delayedExecutor(AGAIN_MS, TimeUnit.MILLISECONDS);
        }
        CompletableFuture.delayedExecutor(WAIT_MS, TimeUnit.MILLISECONDS).execute(() -> expire(n));
        route(n);
    }

    /** Ask {@code n} taken to its store's owner now. */
    private void route(int n) {
        Pending p;
        synchronized (this) {
            p = pending.get(n);
            if (p == null || p.answered) {
                return;
            }
            p.route = null;
        }
        Ask a = p.ask;
        if (a.store != EngineFrames.STORE_BOT) {
            // Before the seats are looked at: a load of theirs coming back from now on is dropped.
            guard(p);
        }
        EngineWorld.Owner at = holder(a);
        if (at instanceof EngineWorld.Fleet f) {
            unguard(p);
            synchronized (this) {
                p.route = Route.FLEET;
            }
            f.link().send(EngineFrames.memoryAsk(n, a.op, a.store, f.world(), f.seat(), "u" + a.user, a.character, NONE, NONE,
                    a.edits));
            return;
        }
        if (at == EngineWorld.Settling.WAIT) {
            unguard(p);
            again(n, p);
            return;
        }
        if (at instanceof EngineWorld.Copy c) {
            unguard(p);
            EngineWorld.Snapshot held = c.world().snapshot(c);
            EngineLink l = hub.anyLink();
            if (held == null) {
                again(n, p);
                return;
            }
            if (l == null) {
                finish(n, outcome(a.id, "unavailable", ""));
                return;
            }
            synchronized (this) {
                p.route = Route.COPY;
                p.copy = c;
                p.mark = held.mark();
            }
            l.send(EngineFrames.memoryAsk(n, a.op, a.store, a.world, 0, "u" + a.user, a.character, held.base(), held.log(), a.edits));
            return;
        }
        CharacterStore store = rows;
        if (store == null) {
            unguard(p);
            finish(n, outcome(a.id, "unavailable", ""));
            return;
        }
        guard(p);
        synchronized (this) {
            p.route = Route.ROW;
            p.rows = null;
            p.reading = true;
        }
        store.hostedMemoryRows(a.user, a.characterId, a.character, a.world).whenComplete((m, e) -> {
            EngineLink l = e != null || m == null ? null : hub.anyLink();
            synchronized (this) {
                p.reading = false;
                if (!p.answered && l != null) {
                    p.rows = m;
                }
            }
            if (p.rows == null) {
                // Answered meanwhile (its time-out ends the guard from here on), or no engine to ask.
                unguard(p);
                finish(n, outcome(a.id, "unavailable", ""));
                return;
            }
            byte[] base;
            byte[] log = NONE;
            if (a.store == EngineFrames.STORE_USER) {
                base = EngineWorld.userRow(m.user());
            } else {
                HostedMemory.Kept k = a.store == EngineFrames.STORE_BOT ? m.bot() : m.world();
                base = k.base();
                log = k.log();
            }
            l.send(EngineFrames.memoryAsk(n, a.op, a.store, a.world, 0, "u" + a.user, a.character, base, log, a.edits));
        });
    }

    /** Ask {@code n}, whose store is settling, looked at again shortly; unavailable once it has waited its while. */
    private void again(int n, Pending p) {
        if (System.nanoTime() - p.settleBy > 0) {
            finish(n, outcome(p.ask.id, "unavailable", "in use: try again shortly"));
            return;
        }
        later.execute(() -> route(n));
    }

    private void guard(Pending p) {
        synchronized (this) {
            if (p.guarded) {
                return;
            }
            p.guarded = true;
        }
        hub.users().guard(p.ask.user);
    }

    private void unguard(Pending p) {
        synchronized (this) {
            if (!p.guarded) {
                return;
            }
            p.guarded = false;
        }
        hub.users().unguard(p.ask.user);
    }

    /**
     * Who holds {@code a}'s store across the hub's worlds: a fleet first, else a seat let go of; settling where any world
     * says so or the user's memory has changes no save stored; null where none holds it.
     */
    private EngineWorld.Owner holder(Ask a) {
        EngineWorld.Owner copy = null;
        boolean settling = false;
        for (EngineWorld w : hub.worlds()) {
            EngineWorld.Owner h = w.holder(a.store, a.user, a.world, a.character);
            if (h instanceof EngineWorld.Fleet) {
                return h;
            }
            settling |= h == EngineWorld.Settling.WAIT;
            if (copy == null && h instanceof EngineWorld.Copy) {
                copy = h;
            }
        }
        if (settling) {
            return EngineWorld.Settling.WAIT;
        }
        if (copy == null && a.store != EngineFrames.STORE_BOT && hub.users().unstored(a.user, a.world)) {
            return EngineWorld.Settling.WAIT;
        }
        return copy;
    }

    /** The engine's answer to ask {@code a.ask()}, on {@code l}'s reader thread. */
    void answered(EngineLink l, EngineFrames.MemoryAnswer a) {
        int n = a.ask();
        Pending p;
        Route route;
        synchronized (this) {
            p = pending.get(n);
            if (p == null || p.answered || p.route == null || p.route == Route.ROW && p.rows == null) {
                return;
            }
            route = p.route;
        }
        Ask ask = p.ask;
        if (a.outcome() == EngineFrames.MEMORY_NOT_HELD) {
            // Its seat's fleet let go of it since: taken to its owner now.
            unguard(p);
            again(n, p);
            return;
        }
        String shown = shown(ask.id, a, route == Route.FLEET);
        boolean edited = ask.op == EngineFrames.EDIT && a.outcome() == EngineFrames.MEMORY_DONE;
        if (!edited || route == Route.FLEET) {
            unguard(p);
            finish(n, shown);
            return;
        }
        if (route == Route.COPY) {
            if (p.copy.world().edited(p.copy, p.mark, a.part(), a.kept(), a.bytes())) {
                finish(n, shown);
            } else {
                // Its seat taken up or ended, or its copy changed, since: made again where the store is now.
                again(n, p);
            }
            return;
        }
        synchronized (this) {
            if (p.answered) {
                return;
            }
            p.writing = true;
        }
        write(n, p, a, shown);
    }

    /**
     * Ask {@code n}'s edit, {@code a}, written to the rows read: where they still hold what was read, else made again on
     * them as they are now; a user's memory the engine changed where it holds it written over an earlier version alone.
     */
    private void write(int n, Pending p, EngineFrames.MemoryAnswer a, String shown) {
        Ask ask = p.ask;
        HostedMemory.Loaded was = p.rows;
        HostedMemory.Kept kept = null;
        HostedMemory.User user = null;
        if (ask.store == EngineFrames.STORE_USER) {
            user = EngineWorld.user(a.bytes(), a.kept());
        } else {
            HostedMemory.Kept k = ask.store == EngineFrames.STORE_BOT ? was.bot() : was.world();
            kept = a.part() == EngineFrames.PART_LOG ? new HostedMemory.Kept(k.base(), concat(k.log(), a.bytes()), a.kept())
                    : new HostedMemory.Kept(a.bytes(), NONE, a.kept());
        }
        boolean live = a.part() == EngineFrames.MEMORY_LIVE;
        HostedMemory.Kept k = kept;
        HostedMemory.User u = user;
        rows.hostedMemoryReplace(ask.user, ask.characterId, ask.character, ask.world, was, k == null ? HostedMemory.Kept.EMPTY : k,
                u == null ? HostedMemory.User.NONE : u).whenComplete((written, e) -> {
                    if (e != null) {
                        wrote(p);
                        finish(n, outcome(ask.id, "unavailable", ""));
                    } else if (written) {
                        if (ask.store != EngineFrames.STORE_BOT) {
                            hub.users().replaced(ask.user, ask.world, k, u);
                        }
                        wrote(p);
                        finish(n, shown);
                    } else if (live) {
                        rows.hostedMemoryRows(ask.user, 0, "", 0).whenComplete((m, e2) -> {
                            if (e2 != null || m.user().version() >= u.version()) {
                                // Stored since at its version or past it, which holds the edit: done.
                                wrote(p);
                                finish(n, e2 != null ? outcome(ask.id, "unavailable", "") : shown);
                                return;
                            }
                            p.rows = m;
                            write(n, p, a, shown);
                        });
                    } else {
                        // The row changed since it was read: the edit made again on it as it is now.
                        wrote(p);
                        route(n);
                    }
                });
    }

    /** Ask {@code p}'s edit written, or given up: its guard ends. */
    private void wrote(Pending p) {
        synchronized (this) {
            p.writing = false;
        }
        unguard(p);
    }

    private static byte[] concat(byte[] a, byte[] b) {
        byte[] out = java.util.Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }

    /**
     * Ask {@code n} unanswered past {@link #WAIT_MS}: answered so, and let go of. Its guard ends here, unless its rows are
     * being read or its edit written: once that is done.
     */
    private void expire(int n) {
        Pending p;
        boolean unguard;
        synchronized (this) {
            p = pending.remove(n);
            if (p == null || p.answered) {
                return;
            }
            p.answered = true;
            unguard = !p.reading && !p.writing;
        }
        if (unguard) {
            unguard(p);
        }
        p.answer.accept(outcome(p.ask.id, "unavailable", "no answer"));
    }

    /** Ask {@code n} answered {@code json}, once. */
    private void finish(int n, String json) {
        Pending p;
        synchronized (this) {
            p = pending.remove(n);
            if (p == null || p.answered) {
                return;
            }
            p.answered = true;
        }
        p.answer.accept(json);
    }

    /** The website's {@code memory} event's data of the engine's answer {@code a}; {@code live} where a seat's fleet gave it. */
    private String shown(long id, EngineFrames.MemoryAnswer a, boolean live) {
        String outcome = switch (a.outcome()) {
            case EngineFrames.MEMORY_DONE -> "done";
            case EngineFrames.MEMORY_REFUSED -> "refused";
            default -> "unreadable";
        };
        StringBuilder b = head(id, outcome, a.why());
        String hex = Long.toHexString(a.version());
        b.append(",\"version\":\"").append("0".repeat(16 - hex.length())).append(hex).append('"');
        b.append(",\"live\":").append(live).append(",\"kept\":").append(a.kept()).append(",\"cap\":").append(a.cap());
        if (a.tree().length > 0) {
            // The engine's JSON as it came: the website reads it.
            b.append(",\"tree\":").append(new String(a.tree(), StandardCharsets.UTF_8));
        }
        return b.append('}').toString();
    }

    private static String outcome(long id, String outcome, String why) {
        return head(id, outcome, why).append('}').toString();
    }

    /**
     * An answer's JSON up to its why, its object open. Written by hand: the JVM's world also runs in the browser's sandbox,
     * whose class library has no JSON mapper.
     */
    private static StringBuilder head(long id, String outcome, String why) {
        StringBuilder b = new StringBuilder(64).append("{\"id\":").append(id).append(",\"outcome\":\"").append(outcome)
                .append("\",\"why\":\"");
        for (int i = 0; i < why.length(); i++) {
            char c = why.charAt(i);
            if (c == '"' || c == '\\') {
                b.append('\\').append(c);
            } else if (c < 0x20) {
                b.append("\\u00").append(Character.forDigit(c >> 4, 16)).append(Character.forDigit(c & 15, 16));
            } else {
                b.append(c);
            }
        }
        return b.append('"');
    }

    /** {@code msg} as an ask; {@link IllegalArgumentException} for one that is not. */
    private static Ask parse(JsonNode msg, long id) {
        long user = msg.path("user").asLong(0);
        if (user <= 0) {
            throw new IllegalArgumentException("no user");
        }
        int store = switch (msg.path("store").asString("")) {
            case "bot" -> EngineFrames.STORE_BOT;
            case "world" -> EngineFrames.STORE_WORLD;
            case "user" -> EngineFrames.STORE_USER;
            default -> throw new IllegalArgumentException("no store " + msg.path("store"));
        };
        int world = store == EngineFrames.STORE_WORLD ? msg.path("world").asInt(0) : 0;
        if (store == EngineFrames.STORE_WORLD && (world <= 0 || world > 0xFFFF)) {
            throw new IllegalArgumentException("no world " + msg.path("world"));
        }
        long characterId = store == EngineFrames.STORE_BOT ? msg.path("characterId").asLong(0) : 0;
        String character = store == EngineFrames.STORE_BOT ? msg.path("character").asString("") : "";
        if (store == EngineFrames.STORE_BOT && (characterId <= 0 || character.isEmpty() || character.length() > 64)) {
            throw new IllegalArgumentException("no character");
        }
        JsonNode edits = msg.get("edits");
        if (edits == null || edits.isNull()) {
            return new Ask(id, user, EngineFrames.SHOW, store, world, characterId, character, NONE);
        }
        if (!edits.isArray() || edits.size() > EDITS_MOST) {
            throw new IllegalArgumentException("edits are a list of at most " + EDITS_MOST);
        }
        byte[] bytes = edits.toString().getBytes(StandardCharsets.UTF_8);
        if (bytes.length > EDIT_BYTES) {
            throw new IllegalArgumentException("edits of at most " + EDIT_BYTES + " bytes");
        }
        return new Ask(id, user, EngineFrames.EDIT, store, world, characterId, character, bytes);
    }
}
