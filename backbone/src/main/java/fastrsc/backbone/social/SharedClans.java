package fastrsc.backbone.social;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.server.CheckResult;
import fastrsc.server.social.ClanBook;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.function.Predicate;
import java.util.function.ToIntFunction;

/**
 * The deployment's clans as one clan world holds them (design §8): one set across every realm and world, kept in
 * Postgres ({@link ClanStore}) and followed over the bus. Game thread only, but for the writes, which run on a lane of
 * their own live and in the host's step in lockstep.
 *
 * <ul>
 *   <li><b>Here at once.</b> An op this world submits applies to what its players see at once, as upstream's does,
 *       and waits to be written.
 *   <li><b>One order.</b> Each op is checked and applied by the record and put on the bus in one transaction
 *       ({@link ClanStore#apply}), to every clan world and back to this one. Every world applies every op in the bus's
 *       order to its {@code confirmed} clans, which are the same everywhere; another world's op is shown to this world's
 *       players as it applies ({@link ClanBook.Listener#arrived}).
 *   <li><b>Settling.</b> While this world's own ops are on their way, its players see {@code confirmed} with those ops
 *       after it. At each tick boundary the view is made again from {@code confirmed}; an op the record refused, or one
 *       another world's came before, can leave the players shown otherwise, and they are told
 *       ({@link ClanBook.Listener#reconciled}).
 *   <li><b>A world that boots</b> loads the record after it joined the bus; an op it then reads that the record already
 *       held is passed over by the clan's version.
 * </ul>
 */
public final class SharedClans implements ClanBook {

    /** Orders the record's transactions with the bus's writes when the bus is not in the database (worlds in one JVM). */
    private static final Object MEMORY_ORDER = new Object();

    /**
     * What waits to be written, in the order made: an op for the record, or a plain message, and its number, this world's
     * next from 1, which its transaction leaves on the world's row so that one asked again after its commit's answer was
     * lost is not written twice.
     */
    private record Item(ClanOp op, Message plain, long number) {}

    private final Endpoint endpoint;
    private final Database db;
    private final int world;
    private final long instance;
    private final Predicate<String> onlineElsewhere;
    private final ToIntFunction<String> clanWorldOf;
    private final ConcurrentLinkedQueue<Item> outbox = new ConcurrentLinkedQueue<>();
    /** Live: whether a writer is running; one at a time, so the writes keep their order. */
    private final java.util.concurrent.atomic.AtomicBoolean writing;
    private ClanState confirmed;
    private ClanState visible;
    /** This world's ops not yet read back from the bus, in the order submitted. */
    private final ArrayDeque<Item> pending = new ArrayDeque<>();
    /**
     * The numbers of the ops the writer gave up ({@link #drainLive}), whose echo never comes: the writer's to add, the
     * game thread's to take out of {@link #pending} before it matches an echo to its op.
     */
    private final ConcurrentLinkedQueue<Long> givenUp = new ConcurrentLinkedQueue<>();
    private final List<Refused> refused = new ArrayList<>();
    /**
     * A clan this world makes is known here by a negative id until the record gives it one, so it is never taken for a
     * clan another world made meanwhile. The record's ids, by this world's: an op written after a create names its clan
     * by the record's (0 for a create refused, which names no clan). Writer's only.
     */
    private final java.util.Map<Integer, Integer> assigned = new java.util.HashMap<>();
    /** The same, game thread's: what the record gave each of this world's creates read back while ops on it are pending. */
    private final java.util.Map<Integer, Integer> madeAs = new java.util.HashMap<>();
    private int unconfirmed;
    /** The last item's number. Game thread's. */
    private long items;
    /**
     * The message the last attempt at the item being written put on the bus, or would post after the commit on a bus
     * outside the database: one that landed with its answer lost is posted so when asked again. Writer's only.
     */
    private Message attempted;
    private boolean settling;
    private Listener listener;
    /** The writer's failures: an outage waited out, anything else settled at once. */
    private final fastrsc.backbone.Outage outage;

    /**
     * @param onlineElsewhere whether a player of this name is online on another clan world
     * @param clanWorldOf the number of the other clan world a player of this name is online on, 0 for none
     */
    SharedClans(Endpoint endpoint, Database db, Predicate<String> onlineElsewhere, ToIntFunction<String> clanWorldOf) {
        this.endpoint = endpoint;
        this.db = db;
        this.world = endpoint.world();
        this.instance = endpoint.instance();
        this.onlineElsewhere = onlineElsewhere;
        this.clanWorldOf = clanWorldOf;
        this.confirmed = ClanStore.load(db);
        this.visible = confirmed;
        this.writing = endpoint.mode() == Endpoint.Mode.LIVE ? new java.util.concurrent.atomic.AtomicBoolean() : null;
        this.outage = new fastrsc.backbone.Outage("clans of world " + world, System.err::println);
    }

    /** Where the writer's failures are logged: the world's log. */
    void log(java.util.function.Consumer<String> log) {
        outage.log(log);
    }

    @Override
    public ClanState state() {
        return visible;
    }

    @Override
    public ClanState.Effect submit(ClanOp op) {
        if (op instanceof ClanOp.Create c) {
            op = new ClanOp.Create(-++unconfirmed, c.name(), c.tag(), c.leader());
        }
        if (visible == confirmed) {
            visible = confirmed.copy();
        }
        ClanState.Effect e = visible.apply(op, op.clan());
        Item it = new Item(op, null, ++items);
        pending.add(it);
        enqueue(it);
        return e;
    }

    @Override
    public boolean onlineElsewhere(String username) {
        return onlineElsewhere.test(username);
    }

    @Override
    public boolean invite(String inviter, int inviterGroup, String invited) {
        int to = clanWorldOf.applyAsInt(invited);
        if (to == 0) {
            return false;
        }
        enqueue(new Item(null, Message.of(to, Wire.CLAN_INVITE, Wire.clanInvite(new Wire.ClanInvite(inviter, inviterGroup, invited))),
                ++items));
        return true;
    }

    @Override
    public void note(String to, Note line) {
        int at = clanWorldOf.applyAsInt(to);
        if (at != 0) {
            enqueue(new Item(null, Message.of(at, Wire.CLAN_NOTE, Wire.clanNote(new Wire.ClanNote(to, line.kind(), line.text()))),
                    ++items));
        }
    }

    @Override
    public void listener(Listener l) {
        this.listener = l;
    }

    Listener listener() {
        return listener;
    }

    private void enqueue(Item it) {
        outbox.add(it);
        if (writing != null && writing.compareAndSet(false, true)) {
            Thread.ofVirtual().name("clans-" + world).start(this::drainLive);
        }
    }

    // ---- the tick boundary ----

    /** Before what arrived is applied: the players' view is {@code confirmed} again while it is. */
    void begin() {
        if (visible != confirmed) {
            visible = confirmed;
            settling = true;
        }
    }

    /** One clan message, in the bus's order. */
    void received(Message m) {
        switch (m.kind()) {
            case Wire.CLAN -> {
                Wire.ClanMessage cm = Wire.clan(m.body());
                boolean mine = m.from() == world && m.instance() == instance;
                if (mine) {
                    // Every op given up before this one was written is known by now.
                    forgetGivenUp();
                    pending.poll();
                    if (cm.op() instanceof ClanOp.Create cr) {
                        madeAs.put(cr.clan(), cm.accepted() ? cm.clan() : 0);
                    }
                    if (!cm.accepted()) {
                        // The record decided on the clans at this point of the bus's order, which confirmed now holds: its
                        // reason is this one, or none when it could not decide the op.
                        refused.add(new Refused(cm.op(), confirmed.refusal(cm.op())));
                    }
                    settling = true;
                }
                if (!cm.accepted() || included(cm)) {
                    return;
                }
                ClanState.Effect e = confirmed.apply(cm.op(), cm.clan());
                if (!(cm.op() instanceof ClanOp.Chat)) {
                    e.clan().version = cm.version();
                }
                if (!mine && listener != null) {
                    listener.arrived(e);
                }
            }
            case Wire.CLAN_INVITE -> {
                Wire.ClanInvite i = Wire.clanInvite(m.body());
                if (listener != null) {
                    listener.invited(i.inviter(), i.inviterGroup(), i.invited());
                }
            }
            case Wire.CLAN_NOTE -> {
                Wire.ClanNote n = Wire.clanNote(m.body());
                if (listener != null) {
                    listener.noted(n.to(), new Note(n.kind(), n.text()));
                }
            }
            default -> throw new IllegalArgumentException("not a clan message: " + m.kind());
        }
    }

    /** Whether {@code confirmed} already holds the op, as the record it loaded had it. */
    private boolean included(Wire.ClanMessage cm) {
        ClanState.Clan c = confirmed.clan(cm.clan());
        return switch (cm.op()) {
            case ClanOp.Create cr -> c != null;
            case ClanOp.Chat ch -> c == null;
            default -> c == null || c.version >= cm.version();
        };
    }

    /**
     * The ops the writer gave up out of {@link #pending}: refused, as the record would refuse an op it could not decide,
     * since none of them was written.
     */
    private void forgetGivenUp() {
        for (Long n; (n = givenUp.poll()) != null; ) {
            for (java.util.Iterator<Item> i = pending.iterator(); i.hasNext(); ) {
                Item it = i.next();
                if (it.number() == n) {
                    i.remove();
                    if (it.op() instanceof ClanOp.Create cr) {
                        madeAs.put(cr.clan(), 0);
                    }
                    refused.add(new Refused(it.op(), null));
                    settling = true;
                    break;
                }
            }
        }
    }

    /** After what arrived: this world's ops still on their way applied after {@code confirmed}, and the players told. */
    void settle() {
        forgetGivenUp();
        if (!pending.isEmpty()) {
            visible = confirmed.copy();
            for (Item it : pending) {
                ClanOp op = it.op();
                if (op.clan() < 0 && !(op instanceof ClanOp.Create)) {
                    op = withClan(op, madeAs.getOrDefault(op.clan(), op.clan()));
                }
                if (visible.refusal(op) == null) {
                    visible.apply(op, op.clan());
                }
            }
        }
        if (pending.isEmpty()) {
            madeAs.clear();
        }
        if (settling && listener != null) {
            listener.reconciled(List.copyOf(refused));
        }
        refused.clear();
        settling = false;
    }

    // ---- the writes ----

    /**
     * Lockstep: writes everything submitted, in order, now, until the instance is found down, after which nothing more
     * of it is written, as on a live world. Game thread, in the host's step. A failure the record cannot settle (the
     * database out of reach, or the refusal itself unwritable) is the host's.
     */
    void drain() {
        for (Item it; (it = outbox.peek()) != null; ) {
            if (!write(it)) {
                return;
            }
            outbox.poll();
        }
    }

    /**
     * Live: writes what is queued, in order, until the world is fenced. An outage is waited out and logged; an item the
     * database fails on otherwise is never tried again ({@link #write}).
     */
    private void drainLive() {
        long backoff = 50;
        while (true) {
            for (Item it; (it = outbox.peek()) != null; ) {
                try {
                    if (!write(it)) {
                        return;
                    }
                    outage.reached();
                    outbox.poll();
                    backoff = 50;
                } catch (RuntimeException e) {
                    if (!outage.waitOut(e)) {
                        // Not even its refusal could be written: the item is given up, loudly.
                        outage.line("could not write " + describe(it) + ", given up: " + e);
                        if (it.op() != null) {
                            givenUp.add(it.number());
                        }
                        outbox.poll();
                        continue;
                    }
                    try {
                        Thread.sleep(backoff);
                    } catch (InterruptedException ie) {
                        return;
                    }
                    backoff = Math.min(2_000, backoff * 2);
                }
            }
            writing.set(false);
            // An item queued after the last peek and before the flag fell starts no writer of its own.
            if (outbox.isEmpty() || !writing.compareAndSet(false, true)) {
                return;
            }
        }
    }

    /**
     * One item, as {@link #write(Item, boolean)} writes it. When the database fails on it for any reason but an outage
     * (the record failing on the op, a statement the database refuses), trying again would fail again: the failure is
     * logged once, and an op goes on the bus as refused instead, so every world passes over it and this one settles its
     * view; a plain message is dropped. An outage is thrown, to be waited out.
     */
    @CheckResult
    private boolean write(Item it) {
        try {
            return write(it, false);
        } catch (RuntimeException e) {
            if (fastrsc.backbone.Outage.outOfReach(e)) {
                throw e;
            }
            outage.line("the record failed on " + describe(it) + (it.op() != null ? ", refused" : ", dropped") + ": " + e);
            return write(it, true);
        }
    }

    private String describe(Item it) {
        return it.op() != null ? "op " + recorded(it.op()) : "message " + it.plain().kind() + " to world " + it.plain().to();
    }

    /** {@code op} as the record takes it: a clan this world made named by the record's id once it has one. */
    private ClanOp recorded(ClanOp op) {
        return op.clan() < 0 && !(op instanceof ClanOp.Create) ? withClan(op, assigned.getOrDefault(op.clan(), 0)) : op;
    }

    /**
     * One item in one transaction, which first checks this world's instance is up, as the bus's writes do, and leaves the
     * item's number on the world's row: an op through the record with its verdict on the bus, a plain message on the bus;
     * with {@code refuse}, the op as refused, and no plain message. An item whose number the row holds already landed in
     * an attempt whose answer was lost, and is not written again. False when the instance is no longer up, and nothing is
     * written.
     */
    @CheckResult
    private boolean write(Item it, boolean refuse) {
        synchronized (MEMORY_ORDER) {
            boolean up = db.tx(c -> {
                try (PreparedStatement p = c.prepareStatement(
                        "UPDATE worlds SET clan_item = ? WHERE number = ? AND instance = ? AND up AND clan_item < ?")) {
                    p.setLong(1, it.number());
                    p.setInt(2, world);
                    p.setLong(3, instance);
                    p.setLong(4, it.number());
                    if (p.executeUpdate() == 0) {
                        try (PreparedStatement q = c.prepareStatement("SELECT up AND instance = ? FROM worlds WHERE number = ?")) {
                            q.setLong(1, instance);
                            q.setInt(2, world);
                            try (ResultSet rs = q.executeQuery()) {
                                return rs.next() && rs.getBoolean(1);
                            }
                        }
                    }
                }
                attempted = null;
                Message m = it.plain();
                if (m != null && refuse) {
                    return true;
                }
                if (m == null) {
                    ClanOp op = recorded(it.op());
                    ClanStore.Verdict v = refuse ? new ClanStore.Verdict(false, op.clan(), 0, null) : ClanStore.apply(c, op);
                    if (op instanceof ClanOp.Create) {
                        assigned.put(op.clan(), v.accepted() ? v.clan() : 0);
                    }
                    m = Message.of(Message.ALL_WORLDS, Wire.CLAN, Wire.clan(new Wire.ClanMessage(op, v.accepted(), v.clan(), v.version())));
                }
                attempted = endpoint.postWithin(c, m) ? null : m;
                return true;
            });
            if (up && attempted != null) {
                endpoint.post(attempted);
            }
            attempted = null;
            return up;
        }
    }

    /** {@code op} about clan {@code id}. */
    private static ClanOp withClan(ClanOp op, int id) {
        return switch (op) {
            case ClanOp.Create o -> o;
            case ClanOp.Join o -> new ClanOp.Join(id, o.username(), o.group(), o.preferredIcon());
            case ClanOp.Leave o -> new ClanOp.Leave(id, o.username());
            case ClanOp.Rank o -> new ClanOp.Rank(id, o.actor(), o.username(), o.rank());
            case ClanOp.Settings o -> new ClanOp.Settings(id, o.actor(), o.setting(), o.state());
            case ClanOp.Chat o -> new ClanOp.Chat(id, o.from(), o.fromGroup(), o.fromPreferredIcon(), o.text());
        };
    }
}
