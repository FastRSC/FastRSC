package fastrsc.server.net;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * One hosted engine's link (docs/hosted-engine.md §2): its byte stream, the launcher link's wire with the trusted
 * extension ({@link HostedWire}), read into frames ({@link EngineFrames}), its commands handed to the worlds it is served,
 * and each world's frame written as its tick ends. Whatever carries the stream feeds it ({@link #feed}) on one thread,
 * and takes what it writes through its {@link Peer}. A frame that breaks the protocol closes the link, after an
 * {@link EngineFrames#ERROR}. A deliberate deviation (design §2, D-hosted-engine).
 */
public final class EngineLink {

    /** The far end: where the link's bytes go, each frame's whole and in order, never blocking. */
    public interface Peer {
        void write(byte[] bytes);

        /** Closes the far end once what was written has gone. */
        void close();
    }

    private final EngineLinks hub;
    private final Peer peer;
    private final int only;
    private final int ordinal;
    private final HostedWire.ServerEnd wire;
    private final Map<Integer, EngineWorld> served = new HashMap<>();
    /**
     * Each world's last join on the link, served or left: COMMANDS of an earlier join, or of one that left (LEFT), were on
     * their way when it left and are let go.
     */
    private final Map<Integer, Integer> joins = new HashMap<>();
    /** The programs sent on the link, by world, by their SHA-256 in hex: each goes once (PROGRAM). */
    private final Map<Integer, java.util.Set<String>> programs = new HashMap<>();
    private boolean welcomed;
    private volatile boolean closing;
    private volatile long written;

    EngineLink(EngineLinks hub, HostedWire.Trusted grant, Peer peer, int only, int ordinal) {
        this.wire = new HostedWire.ServerEnd(grant);
        this.hub = hub;
        this.peer = peer;
        this.only = only;
        this.ordinal = ordinal;
    }

    public int ordinal() {
        return ordinal;
    }

    /** The bytes handed to the peer so far. */
    public long bytesWritten() {
        return written;
    }

    /** Whether the link was welcomed and is not closing: an ask of no seat may go to it. */
    synchronized boolean open() {
        return welcomed && !closing;
    }

    /** Whether the server has closed the link. */
    public boolean closing() {
        return closing;
    }

    /** {@code n} bytes from {@code b} at {@code off}, as they arrived. */
    public synchronized void feed(byte[] b, int off, int n) {
        if (closing) {
            return;
        }
        try {
            wire.feed(b, off, n, this::frame);
        } catch (EngineFrames.Malformed e) {
            error(e.getMessage());
        }
        // Counted once handled: what a stepped host waits for before a tick (GameServer's engineLinksRead).
        hub.read(n);
    }

    private void frame(EngineFrames.Frame f) {
        if (closing) {
            return;
        }
        EngineFrames.In in = new EngineFrames.In(f.body());
        switch (f.type()) {
            case EngineFrames.HELLO -> hello(in);
            case EngineFrames.COMMANDS -> commands(in);
            case EngineFrames.MEMORY_ANSWER -> {
                if (!welcomed) {
                    throw new EngineFrames.Malformed("MEMORY before HELLO");
                }
                hub.asks().answered(this, EngineFrames.memoryAnswer(in));
            }
            default -> throw new EngineFrames.Malformed("no frame of type " + f.type());
        }
    }

    private void hello(EngineFrames.In in) {
        int protocol = in.u16();
        done(in);
        if (welcomed) {
            throw new EngineFrames.Malformed("a second HELLO");
        }
        if (protocol != EngineFrames.PROTOCOL) {
            throw new EngineFrames.Malformed("protocol " + protocol + ", where this server speaks " + EngineFrames.PROTOCOL);
        }
        welcomed = true;
        List<EngineWorld> worlds = hub.serve(this, only);
        EngineFrames.Out o = new EngineFrames.Out();
        o.u16(EngineFrames.PROTOCOL).u16(worlds.size());
        for (EngineWorld w : worlds) {
            served.put(w.number, w);
            o.u16(w.number).u32(w.tickMs).u32(joins.merge(w.number, 1, Integer::sum));
        }
        send(EngineFrames.frame(EngineFrames.WELCOME, o.toByteArray()));
        for (EngineWorld w : worlds) {
            w.serve(this);
        }
        hub.welcomed(this, worlds);
    }

    /**
     * World {@code w}, attached after the link's WELCOME, served from now on where the link may serve it: the engine is
     * told (JOINED), then sent the world's bots wanted, as a WELCOME's worlds are. A link not welcomed yet takes it with
     * its HELLO, and one serving it already is told nothing.
     */
    synchronized void join(EngineWorld w) {
        if (!welcomed || closing || only >= 0 && w.number != only || served.containsKey(w.number)) {
            return;
        }
        served.put(w.number, w);
        int join = joins.merge(w.number, 1, Integer::sum);
        send(EngineFrames.frame(EngineFrames.JOINED, new EngineFrames.Out().u16(w.number).u32(w.tickMs).u32(join).toByteArray()));
        w.serve(this);
        hub.welcomed(this, List.of(w));
    }

    /** World {@code w} closed: the engine is told (LEFT), and the world's programs on the link are forgotten with it. */
    synchronized void leave(EngineWorld w) {
        if (!served.remove(w.number, w)) {
            return;
        }
        programs.remove(w.number);
        send(EngineFrames.frame(EngineFrames.LEFT, new EngineFrames.Out().u16(w.number).toByteArray()));
    }

    /** Whether the link serves world {@code number}. */
    synchronized boolean serves(int number) {
        return served.containsKey(number);
    }

    /**
     * Tells the link world {@code w}'s join it serves wants {@code runs} run, each program the link has not had first, and
     * {@code stops} stopped, then each program it had that none of {@code live} runs forgotten, in BOTS frames ({@link
     * #bots}); nothing where it does not serve {@code w}: a world that left since, or joined again since, is told its own
     * bots with its JOINED. One lock for the making and the sending, so a LEFT or a JOINED comes before or after them all.
     */
    synchronized void sendBots(EngineWorld w, List<EngineLinks.Wanted> runs, List<Long> stops, java.util.Set<String> live) {
        if (served.get(w.number) != w) {
            return;
        }
        for (byte[] f : bots(w.number, runs, stops, live)) {
            send(f);
        }
    }

    /**
     * The BOTS frames telling the link world {@code world} wants {@code runs} run, each program the link has not had
     * first, and {@code stops} stopped, then each program it had that none of {@code live} runs forgotten; each frame's
     * entries at most about {@link EngineFrames#BOTS_FRAME} bytes.
     */
    synchronized List<byte[]> bots(int world, List<EngineLinks.Wanted> runs, List<Long> stops, java.util.Set<String> live) {
        java.util.Set<String> had = programs.computeIfAbsent(world, k -> new java.util.HashSet<>());
        List<byte[]> out = new ArrayList<>();
        EngineFrames.Out entries = new EngineFrames.Out();
        int n = 0;
        for (long id : stops) {
            entries.u8(EngineFrames.STOP).u64(id);
            n++;
        }
        for (EngineLinks.Wanted b : runs) {
            byte[] hash = EngineFrames.unhex(b.program());
            if (had.add(b.program())) {
                byte[] ir = b.ir().getBytes(java.nio.charset.StandardCharsets.UTF_8);
                if (n > 0 && entries.size() + ir.length > EngineFrames.BOTS_FRAME) {
                    out.add(EngineLinks.bots(world, n, entries));
                    entries = new EngineFrames.Out();
                    n = 0;
                }
                entries.u8(EngineFrames.PROGRAM).bytes(hash, 0, hash.length).u32(ir.length).bytes(ir, 0, ir.length);
                n++;
            }
            entries.u8(EngineFrames.RUN).u64(b.id()).str(b.user()).str(b.character()).str(b.token()).bytes(hash, 0, hash.length);
            entries.u16(b.mine().length);
            for (long h : b.mine()) {
                entries.u64(h);
            }
            n++;
            if (entries.size() > EngineFrames.BOTS_FRAME || n == 0xFFFF) {
                out.add(EngineLinks.bots(world, n, entries));
                entries = new EngineFrames.Out();
                n = 0;
            }
        }
        for (java.util.Iterator<String> it = had.iterator(); it.hasNext(); ) {
            String p = it.next();
            if (!live.contains(p)) {
                byte[] hash = EngineFrames.unhex(p);
                entries.u8(EngineFrames.FORGET).bytes(hash, 0, hash.length);
                n++;
                it.remove();
                if (n == 0xFFFF) {
                    out.add(EngineLinks.bots(world, n, entries));
                    entries = new EngineFrames.Out();
                    n = 0;
                }
            }
        }
        if (n > 0) {
            out.add(EngineLinks.bots(world, n, entries));
        }
        return out;
    }

    private void commands(EngineFrames.In in) {
        if (!welcomed) {
            throw new EngineFrames.Malformed("COMMANDS before HELLO");
        }
        int number = in.u16();
        long join = in.u32();
        Integer latest = joins.get(number);
        if (latest == null || join < 1 || join > latest) {
            throw new EngineFrames.Malformed("no join " + join + " of world " + number + " on this link");
        }
        EngineWorld w = served.get(number);
        if (w == null || join != latest) {
            return;
        }
        long count = in.u32();
        for (long i = 0; i < count; i++) {
            int kind = in.u8();
            int seat = (int) in.u32();
            EngineFrames.In body = new EngineFrames.In(in.bytes(in.u16()));
            switch (kind) {
                case EngineFrames.OPEN -> {
                    String username = body.str();
                    String token = body.str();
                    String address = body.str();
                    int interests = body.u16();
                    done(body);
                    w.open(this, seat, username, token, address, interests);
                }
                case EngineFrames.CLOSE -> {
                    done(body);
                    w.close(this, seat);
                }
                case EngineFrames.DETACH -> {
                    done(body);
                    w.detach(this, seat);
                }
                case EngineFrames.COMMAND -> {
                    int command = body.u8();
                    w.command(this, seat, command, body.bytes(body.left()));
                }
                case EngineFrames.MEMORY -> {
                    int store = body.u8();
                    int part = body.u8();
                    boolean last = body.u8() != 0;
                    long kept = body.u64();
                    w.memory(this, seat, store, part, last, kept, body.bytes(body.left()));
                }
                case EngineFrames.SNAPSHOT -> {
                    done(body);
                    w.snapshot(this);
                }
                case EngineFrames.CHECK_VIEWS -> {
                    done(body);
                    w.checkViews(this, seat);
                }
                case EngineFrames.INTEREST -> {
                    int interests = body.u16();
                    done(body);
                    w.interests(this, seat, interests);
                }
                case EngineFrames.STATUS -> {
                    long bot = body.u64();
                    int state = body.u8();
                    int end = body.u8();
                    int code = body.u8();
                    String why = body.str();
                    byte[] last = body.bytes(body.u16());
                    done(body);
                    if (state < EngineFrames.STATE_RUNNING || state > EngineFrames.STATE_STOPPED || end > EngineFrames.END_DETACHED) {
                        throw new EngineFrames.Malformed("a STATUS of state " + state + ", end " + end);
                    }
                    w.status(this, seat, new EngineLinks.Status(w.number, bot, state, end, code, why), last);
                }
                case EngineFrames.CPU -> {
                    int turn = body.u8();
                    long taken = body.u32();
                    long bucket = body.u32();
                    done(body);
                    w.cpu(this, seat, turn, taken, bucket);
                }
                case EngineFrames.VARS -> {
                    String json = body.str();
                    done(body);
                    w.vars(this, seat, json);
                }
                case EngineFrames.HEARD -> {
                    int n = body.u8();
                    if (n < 1 || n > BotWatch.LINES_A_TICK) {
                        throw new EngineFrames.Malformed("a HEARD of " + n + " lines");
                    }
                    String[][] lines = new String[n][];
                    for (int k = 0; k < n; k++) {
                        String from = body.str();
                        lines[k] = new String[] {"public", from, body.str()};
                    }
                    done(body);
                    w.heard(this, seat, lines);
                }
                case EngineFrames.NOTES -> {
                    int flags = body.u8();
                    String status =
                            (flags & EngineFrames.NOTES_STATUS) != 0 ? BotNotes.status(body.bytes(body.u16()), w::defName) : null;
                    int n = body.u8();
                    List<String> log = new ArrayList<>(n);
                    for (int k = 0; k < n; k++) {
                        log.add(BotNotes.entry(body.bytes(body.u16()), w::defName));
                    }
                    done(body);
                    w.notes(this, seat, status, (flags & EngineFrames.NOTES_WHOLE) != 0, log);
                }
                default -> throw new EngineFrames.Malformed("no entry of kind " + kind);
            }
        }
        done(in);
    }

    private static void done(EngineFrames.In in) {
        if (in.left() != 0) {
            throw new EngineFrames.Malformed(in.left() + " B past a body's fields");
        }
    }

    /** World {@code w}'s TICK {@code frame}, written where the link serves {@code w}: none of a world that left. */
    synchronized void tick(EngineWorld w, byte[] frame) {
        if (served.get(w.number) == w) {
            send(frame);
        }
    }

    /** Writes {@code frame} to the peer on the wire, unless the link is closed. */
    synchronized void send(byte[] frame) {
        if (closing) {
            return;
        }
        byte[] b = wire.write(frame);
        written += b.length;
        peer.write(b);
    }

    private void error(String why) {
        hub.log("the hosted engine's link " + ordinal + " broke the protocol: " + why + "; closing it");
        send(EngineFrames.frame(EngineFrames.ERROR, new EngineFrames.Out().str(why).toByteArray()));
        close();
    }

    /** Closes the link: its seats stay as silent connections. */
    public void close() {
        synchronized (this) {
            if (closing) {
                return;
            }
            closing = true;
        }
        peer.close();
        lost();
    }

    /** The far end is gone: its seats stay as silent connections, their players held to the activity time-out. */
    public void lost() {
        List<EngineWorld> worlds;
        synchronized (this) {
            closing = true;
            worlds = new ArrayList<>(served.values());
            served.clear();
        }
        for (EngineWorld w : worlds) {
            w.lost(this);
        }
        hub.forget(this);
    }

    @Override
    public String toString() {
        return "hosted engine link " + ordinal;
    }
}
