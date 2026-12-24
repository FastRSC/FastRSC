package fastrsc.server.feed;

import fastrsc.map.ChatLine;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.view.ViewSeed;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Queue;
import java.util.Set;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;

/**
 * One world's owner taps (docs/2026-11-24-world-map.md §7.5): for each name a map link asks for that is its token's and
 * online here, a copy of every byte the character's outbox hands its connection ({@link Outbox#tap}), before any ISAAC
 * encoding, after a seed of what its client holds ({@link ViewSeed}). The tap changes no byte a client is sent, and a
 * link only asks: nothing it sends reaches the game. A deliberate deviation (design §2, D-map-link).
 *
 * <p>Threads. A link's reader and writer change its {@link Viewer} and queue it here ({@link #due}). The game thread
 * applies what was asked at the tick's cleanup ({@link #tick}), after every player's update was flushed: it copies each
 * tapped character's bytes once a flush, whatever its viewers, seeds a character once for all the viewers that need one,
 * and hands the tick's work over as one batch. A thread of the taps' fans each batch out to the links, each into its
 * own bounded queue. A batch that does not fit {@link #QUEUED_BYTES} is dropped, and its characters seeded afresh.
 */
public final class OwnTaps implements AutoCloseable {

    /** A link's end: where its OWN frames go, never blocking. */
    public interface Out {
        /**
         * An OWN frame for the name in {@code slot}: {@link #SEED}, {@link #BYTES} or {@link #ENDED}, of world {@code world}'s
         * taps; the link drops it when it watches another world now, and a stream's bytes it has no seed for.
         */
        void own(int world, int slot, int kind, byte[] payload);
    }

    public static final int SEED = 0;
    public static final int BYTES = 1;
    public static final int ENDED = 2;
    /** The most names a link asks for: its INTEREST's. */
    public static final int SLOTS = 16;
    /** A character's bytes kept within a tick at most; past them its viewers are seeded afresh. */
    static final int TAP_BYTES = 1 << 20;
    /** The bytes of batches waiting for the fan-out at most. */
    static final long QUEUED_BYTES = 32L << 20;

    /** A link's interest in its world's characters. Its fields are guarded by itself. */
    public static final class Viewer {
        final Out out;
        private int world = -1;
        /** The names asked for, each folded ({@link ChatLine#name}) at its slot; null for none. */
        private String[] names = new String[0];
        private boolean reseed;
        private boolean gone;

        public Viewer(Out out) {
            this.out = out;
        }

        /** Watches world {@code world}, asking for {@code names} by slot, each as the link's token allows; null for none. */
        public synchronized void set(int world, String[] names) {
            this.world = world;
            String[] folded = new String[Math.min(names.length, SLOTS)];
            for (int i = 0; i < folded.length; i++) {
                folded[i] = names[i] == null ? null : ChatLine.name(names[i]);
            }
            this.names = folded;
        }

        /** Every stream it holds seeded again: its link dropped what it had queued. */
        public synchronized void reseed() {
            reseed = true;
        }

        /** Its link is gone. */
        public synchronized void gone() {
            gone = true;
        }

        /** The names asked for of world {@code number}; null when it is gone or watches another. */
        synchronized String[] wanted(int number) {
            return gone || world != number ? null : names;
        }

        synchronized boolean takeReseed() {
            boolean r = reseed;
            reseed = false;
            return r;
        }
    }

    /** A viewer's place for a character: its slot. */
    private record Member(Viewer viewer, int slot) {}

    private static final Member[] NONE = {};
    private static final byte[] EMPTY = {};

    /** A character tapped, and who views it. Game thread, but {@link #sent}, which its outbox calls on the game thread too. */
    private static final class Tap implements Outbox.Tap {
        final Player player;
        /** The outbox its stream is of ({@link #source}); null while a seat is the first session. */
        Outbox out;
        Member[] members = NONE;
        final List<Member> seeding = new ArrayList<>();
        /** The tick's bytes so far, its first {@link #pendingLength}: the first flush's copy itself, grown by any after. */
        byte[] pending = EMPTY;
        int pendingLength;
        boolean overflow;
        boolean reseedAll;

        Tap(Player player) {
            this.player = player;
            this.out = source(player);
            if (out != null) {
                out.tap = this;
            }
        }

        /** Off every outbox. */
        void untap() {
            if (out != null && out.tap == this) {
                out.tap = null;
            }
            if (player.out.tap == this) {
                player.out.tap = null;
            }
        }

        @Override
        public void sent(byte[] bytes, int length) {
            if (members.length == 0 || overflow || length == 0) {
                return;
            }
            if (pendingLength + length > TAP_BYTES) {
                overflow = true;
                pendingLength = 0;
                pending = EMPTY;
                return;
            }
            if (pendingLength == 0) {
                pending = Arrays.copyOf(bytes, length);
                pendingLength = length;
                return;
            }
            if (pendingLength + length > pending.length) {
                pending = Arrays.copyOf(pending, Math.max(pending.length * 2, pendingLength + length));
            }
            System.arraycopy(bytes, 0, pending, pendingLength, length);
            pendingLength += length;
        }

        void add(Member m) {
            Member[] a = Arrays.copyOf(members, members.length + 1);
            a[members.length] = m;
            members = a;
        }

        void remove(Member m) {
            Member[] a = new Member[members.length - 1];
            int k = 0;
            for (Member x : members) {
                if (!x.equals(m)) {
                    a[k++] = x;
                }
            }
            members = a;
        }
    }

    /** One tick's work for the fan-out, in order: each op's members are sent its payload as its kind. */
    private record Op(Member[] members, int kind, byte[] payload, Tap tap) {}

    private static final class Batch {
        final List<Op> ops = new ArrayList<>();
        long bytes;

        void add(Op op) {
            ops.add(op);
            bytes += (long) op.payload.length * Math.max(1, op.members.length);
        }
    }

    private final GameWorld world;
    private final int number;
    private final Supplier<List<Player>> roster;
    private final Function<Player, List<Outbound>> state;
    private final Consumer<String> log;
    private final Queue<Viewer> due = new ConcurrentLinkedQueue<>();
    private final Set<Viewer> queued = ConcurrentHashMap.newKeySet();
    /** By viewer, the tap at each slot; game thread. */
    private final Map<Viewer, Tap[]> attached = new IdentityHashMap<>();
    private final Map<Player, Tap> taps = new IdentityHashMap<>();
    /** The names asked for and not online, with who asked; looked for again when the world list changes. */
    private final Map<String, List<Member>> waiting = new HashMap<>();
    private List<Player> rosterSeen;
    /** Ends a dropped batch held, sent with the next. */
    private List<Op> carried = new ArrayList<>();
    private final ArrayBlockingQueue<Batch> batches = new ArrayBlockingQueue<>(1024);
    private final AtomicLong queuedBytes = new AtomicLong();
    private final Thread fanOut;
    private volatile boolean closed;

    /**
     * World {@code number}'s taps; {@code roster} the world list, a new list each time it changes; {@code state} what a
     * character's client holds for its panels, as the packets that told it, for its seed.
     */
    public OwnTaps(GameWorld world, int number, Supplier<List<Player>> roster, Function<Player, List<Outbound>> state,
            Consumer<String> log) {
        this.world = world;
        this.number = number;
        this.roster = roster;
        this.state = state;
        this.log = log;
        this.fanOut = Thread.ofVirtual().name("world " + number + " : own taps").start(this::fan);
    }

    public int world() {
        return number;
    }

    /** {@code v} changed what it asks of this world: applied at the next cleanup. Any thread. */
    public void due(Viewer v) {
        if (queued.add(v)) {
            due.add(v);
        }
    }

    /** How many characters are tapped, for the tests and the bench. Game thread. */
    public int tapped() {
        return taps.size();
    }

    /** The tick's cleanup, after every player's update was flushed: the tick's work handed to the fan-out. Game thread. */
    public void tick() {
        if (taps.isEmpty() && due.isEmpty() && waiting.isEmpty() && carried.isEmpty()) {
            return;
        }
        Batch batch = new Batch();
        for (Op op : carried) {
            batch.add(op);
        }
        carried = new ArrayList<>();
        for (Tap t : taps.values()) {
            Outbox from = source(t.player);
            if (from != t.out) {
                handedOver(t, from, batch);
            }
            if (t.overflow) {
                t.overflow = false;
                t.reseedAll = true;
            }
            if (t.pendingLength > 0 && !t.reseedAll && t.out != null) {
                byte[] b = t.pendingLength == t.pending.length ? t.pending : Arrays.copyOf(t.pending, t.pendingLength);
                batch.add(new Op(t.members, BYTES, b, t));
            }
            t.pendingLength = 0;
            t.pending = EMPTY;
        }
        for (Viewer v; (v = due.poll()) != null; ) {
            queued.remove(v);
            apply(v, batch);
        }
        List<Player> now = roster.get();
        if (now != rosterSeen) {
            rosterSeen = now;
            if (!waiting.isEmpty()) {
                lookAgain(batch);
            }
        }
        for (Iterator<Tap> it = taps.values().iterator(); it.hasNext(); ) {
            Tap t = it.next();
            if (t.player.loggedIn) {
                continue;
            }
            it.remove();
            t.untap();
            String name = ChatLine.name(t.player.username);
            for (Member m : t.members) {
                batch.add(new Op(new Member[] {m}, ENDED, new byte[0], null));
                Tap[] at = attached.get(m.viewer);
                if (at != null) {
                    at[m.slot] = null;
                }
                waiting.computeIfAbsent(name, k -> new ArrayList<>()).add(m);
            }
        }
        for (Tap t : taps.values()) {
            if (t.out == null) {
                t.reseedAll = false;
                t.seeding.clear();
                continue;
            }
            if (t.reseedAll) {
                t.reseedAll = false;
                t.seeding.clear();
                t.seeding.addAll(List.of(t.members));
            }
            if (!t.seeding.isEmpty()) {
                batch.add(new Op(t.seeding.toArray(NONE), SEED, ViewSeed.of(world, t.player, state.apply(t.player)), t));
                t.seeding.clear();
            }
        }
        if (batch.ops.isEmpty()) {
            return;
        }
        if (queuedBytes.get() + batch.bytes > QUEUED_BYTES || !batches.offer(batch)) {
            dropped(batch);
            return;
        }
        queuedBytes.addAndGet(batch.bytes);
    }

    /** What {@code v} asks of this world, applied: each slot's tap kept, ended, or started. */
    private void apply(Viewer v, Batch batch) {
        String[] want = v.wanted(number);
        boolean reseed = v.takeReseed();
        Tap[] at = attached.get(v);
        unwait(v, want);
        if (want == null) {
            if (at != null) {
                for (int s = 0; s < SLOTS; s++) {
                    if (at[s] != null) {
                        end(at[s], new Member(v, s), batch);
                    }
                }
                attached.remove(v);
            }
            return;
        }
        if (at == null) {
            at = new Tap[SLOTS];
        }
        boolean any = false;
        for (int s = 0; s < SLOTS; s++) {
            String name = s < want.length ? want[s] : null;
            Tap cur = at[s];
            Member m = new Member(v, s);
            if (cur != null && (name == null || !name.equals(ChatLine.name(cur.player.username)))) {
                end(cur, m, batch);
                at[s] = null;
                cur = null;
            }
            if (cur == null && name != null) {
                Player p = world.onlineByName(name);
                if (online(p)) {
                    at[s] = start(p, m);
                } else {
                    waiting.computeIfAbsent(name, k -> new ArrayList<>()).add(m);
                }
            } else if (cur != null && reseed && !cur.seeding.contains(m)) {
                cur.seeding.add(m);
            }
            any |= at[s] != null;
        }
        if (any) {
            attached.put(v, at);
        } else {
            attached.remove(v);
        }
    }

    /** {@code v}'s waits dropped where it no longer asks for the name at the slot. */
    private void unwait(Viewer v, String[] want) {
        if (waiting.isEmpty()) {
            return;
        }
        for (Iterator<Map.Entry<String, List<Member>>> it = waiting.entrySet().iterator(); it.hasNext(); ) {
            Map.Entry<String, List<Member>> e = it.next();
            e.getValue().removeIf(m -> m.viewer == v);
            if (e.getValue().isEmpty()) {
                it.remove();
            }
        }
    }

    /** The names waited for, looked for again: each one now online tapped for those asking. */
    private void lookAgain(Batch batch) {
        for (Iterator<Map.Entry<String, List<Member>>> it = waiting.entrySet().iterator(); it.hasNext(); ) {
            Map.Entry<String, List<Member>> e = it.next();
            Player p = world.onlineByName(e.getKey());
            if (!online(p)) {
                continue;
            }
            it.remove();
            for (Member m : e.getValue()) {
                Tap[] at = attached.computeIfAbsent(m.viewer, k -> new Tap[SLOTS]);
                if (at[m.slot] == null) {
                    at[m.slot] = start(p, m);
                }
            }
        }
    }

    private static boolean online(Player p) {
        return p != null && p.loggedIn && !p.logoutQueued && p.index >= 0;
    }

    /**
     * What {@code p}'s stream is of: its first session's outbox (D-attach); null where that is a seat's, which is sent no
     * client's bytes and keeps no client's view.
     */
    private static Outbox source(Player p) {
        return p.hosted ? null : p.out;
    }

    /**
     * {@code t}'s character's first session is another now: its stream taken up from {@code from}, whose view its viewers
     * hold none of, so seeded afresh at this cleanup, the tick's bytes dropped; or, for a seat's ({@code from} null), its
     * stream ended until a client's session is first again, then seeded.
     */
    private static void handedOver(Tap t, Outbox from, Batch batch) {
        t.untap();
        if (from != null) {
            from.tap = t;
            t.reseedAll = true;
        } else if (t.out != null) {
            for (Member m : t.members) {
                batch.add(new Op(new Member[] {m}, ENDED, new byte[0], null));
            }
        }
        t.out = from;
    }

    private Tap start(Player p, Member m) {
        Tap t = taps.computeIfAbsent(p, Tap::new);
        t.add(m);
        t.seeding.add(m);
        return t;
    }

    private void end(Tap t, Member m, Batch batch) {
        t.remove(m);
        t.seeding.remove(m);
        batch.add(new Op(new Member[] {m}, ENDED, new byte[0], null));
        if (t.members.length == 0) {
            taps.remove(t.player);
            t.untap();
        }
    }

    /** A batch the fan-out has no room for: its characters seeded afresh at the next cleanup, its ends sent then. */
    private void dropped(Batch batch) {
        for (Op op : batch.ops) {
            if (op.kind == ENDED) {
                carried.add(op);
            } else if (op.tap != null) {
                op.tap.reseedAll = true;
            }
        }
    }

    private void fan() {
        while (!closed) {
            Batch b;
            try {
                b = batches.take();
            } catch (InterruptedException e) {
                return;
            }
            try {
                for (Op op : b.ops) {
                    for (Member m : op.members) {
                        m.viewer.out.own(number, m.slot, op.kind, op.payload);
                    }
                }
            } catch (RuntimeException e) {
                log.accept("world " + number + ": an owner tap's frames failed: " + e);
            } finally {
                queuedBytes.addAndGet(-b.bytes);
            }
        }
    }

    @Override
    public void close() {
        closed = true;
        fanOut.interrupt();
    }
}
