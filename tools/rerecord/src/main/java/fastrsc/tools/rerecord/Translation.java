package fastrsc.tools.rerecord;

import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.harness.wire.Isaac;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.TreeMap;

/**
 * A recording's custom-client (10010) sessions as the client streams of an authentic version: each client packet in
 * that version's form, or dropped where it has none, each delivered before the tick the recording delivered it, with
 * the host's seeds and the connections' opens and closes where the recording has them.
 *
 * <p>Custom layouts are PayloadCustomParser.java's (:463-1069), 235 ones Payload235Parser.java's (:308-731), and those
 * of 196 to 203 Payload203Parser.java's (:48-485), upstream at 273e630b6. A connection whose packets are all dropped
 * (the custom client's config fetch) is not opened. An authentic connection's packets after its login are held to the
 * tick after its join: the server codes them with ISAAC only from the join (LoginPacketHandler.java:209-213), and
 * reads one that comes before without it.
 *
 * <p>A client of 196 to 203 asks for its session id when its connection opens, and logs in once it has the id: its
 * login, and all its connection's later deliveries and close, move to two ticks after the open at the earliest, the
 * reference sending the id at the first tick start a {@code session_id_sender_timer} after the connection
 * (reference LockstepSessionIds). The recording runs on for the most any connection moved. A client of 115 to 177 waits
 * so for the id it is sent unasked, which its login carries ({@link Conn#sessionLogin}); its packets go with their
 * opcodes in the clear. A client of 38 or 69 logs in at once, plainly, as its source did, and frames by a u16 length.
 *
 * <p>As {@link #CUSTOM} the sessions stay custom: every connection opened and every byte delivered as recorded, for a
 * rerun under other settings.
 */
final class Translation {

    /** The custom client's ask for the configs before it logs in (RSCConnectionHandler.java:96-103). */
    private static final int CONFIG_REQUEST = 19;
    private static final int COMMAND = 38;
    private static final int MENU_OPTIONS_SHOWN = 5;
    private static final int BANK_WITHDRAW_MAGIC = 0x12345678;
    private static final int BANK_DEPOSIT_MAGIC = 0x87654321;

    record Delivery(long tick, long offset) {}

    /** A piece of a connection's input in the source: where it starts in the stream, and what its client had read by then. */
    record Seen(long start, long outSeen) {}

    /** The custom client's version, whose sessions go as recorded: a source rerun under other settings. */
    static final int CUSTOM = 10010;

    /** The ticks from a legacy connection's open to the first its login may be delivered on. */
    static final int LOGIN_AFTER_OPEN = 2;

    /** One translated frame: its opcode on the wire, plain or before ISAAC, and the source frame's end it stands for. */
    record Sent(int opcode, long sourceEnd, long end) {}

    /**
     * One source packet after the login: its custom opcode, the end of its frame in the source stream, why it was dropped
     * (null if translated), and the command's text for a command.
     */
    record Source(int opcode, long end, String dropped, String command) {}

    static final class Conn {
        final int source;
        int ordinal = -1;
        long openDue = Rec.NO_TICK;
        long closeDue = Rec.NO_TICK;
        long joinTick = Rec.NO_TICK;
        final ByteArrayOutputStream in = new ByteArrayOutputStream();
        final List<Rec.Deliver> sourceDeliveries = new ArrayList<>();
        /**
         * The source's output: in all, what its client had read when it last wrote, when it closed (-1: never), and the
         * width of the session id it was sent first (0: none recorded).
         */
        long sourceOut;
        long sourceOutSeen;
        long sourceOutAtPeerClose = -1;
        int sourceSessionId;
        final List<Seen> sourceSeen = new ArrayList<>();
        byte[] bytes = new byte[0];
        long loginEnd = -1;
        long sessionRequestEnd = -1;
        /**
         * Where a login that carries the session id starts in {@link #bytes}, and its bytes for an id: written there once
         * the id is read, before the login is delivered. Its length is the same for every id.
         */
        long sessionLoginStart = -1;
        java.util.function.IntFunction<byte[]> sessionLogin;
        long shift;
        int[] keys;
        String username;
        final List<Sent> sent = new ArrayList<>();
        final List<Source> packets = new ArrayList<>();
        final List<Delivery> deliveries = new ArrayList<>();
        final TreeMap<String, Integer> dropped = new TreeMap<>();
        int held;

        Conn(int source) {
            this.source = source;
        }

        boolean kept() {
            return ordinal >= 0;
        }

        int droppedCount() {
            return dropped.values().stream().mapToInt(Integer::intValue).sum();
        }
    }

    final Path source;
    /** The version the sessions become: 235, one of 196 to 203, of 115 to 177, 69, 38, or {@link #CUSTOM} to keep them. */
    final int version;
    final Recording scan;
    /** The 115 client's chat dictionary, the data root's jag words (Payload115Parser.java:685-790). */
    final String[] words;
    final TreeMap<Integer, Conn> conns = new TreeMap<>();
    final TreeMap<Long, List<Long>> seeds = new TreeMap<>();
    final List<Long> ticks = new ArrayList<>();

    private Translation(Path source, int version, Recording scan, String[] words) {
        this.source = source;
        this.version = version;
        this.scan = scan;
        this.words = words;
    }

    static Translation of(Path source, int version, Client235.Rsa rsa, String[] words) throws IOException {
        if (version != Client235.VERSION && version != CUSTOM && !Client69.VERSIONS.contains(version) && !Legacy.VERSIONS.contains(version)
                && !Client177.VERSIONS.contains(version)) {
            throw new IllegalArgumentException("no family of version " + version);
        }
        Translation t = new Translation(source, version, Recording.scan(source), words);
        t.read();
        int ordinal = 0;
        long most = 0;
        for (Conn c : t.conns.values()) {
            if (version == CUSTOM) {
                keep(c);
            } else {
                t.translate(c, rsa);
            }
            if (version == CUSTOM || c.bytes.length > 0 || c.in.size() == 0) {
                c.ordinal = ordinal++;
                most = Math.max(most, c.shift);
            }
        }
        if (!t.ticks.isEmpty()) {
            long last = t.ticks.getLast();
            for (long k = last + 1; k <= last + most; k++) {
                t.ticks.add(k);
            }
        }
        return t;
    }

    boolean legacy() {
        return Legacy.VERSIONS.contains(version);
    }

    /** A family of 115 to 177: no ISAAC, the session id in the login. */
    boolean clear() {
        return Client177.VERSIONS.contains(version);
    }

    /** 38 or 69: u16 frames, a plain login that waits for nothing. */
    boolean retro() {
        return Client69.VERSIONS.contains(version);
    }

    /** A custom session as recorded: its bytes, each delivered when the source delivered it. */
    static void keep(Conn c) {
        c.bytes = c.in.toByteArray();
        for (Rec.Deliver d : c.sourceDeliveries) {
            c.deliveries.add(new Delivery(d.tick(), d.offset()));
        }
    }

    private Conn conn(int id) {
        return conns.computeIfAbsent(id, Conn::new);
    }

    private void read() throws IOException {
        try (RrecReader r = RrecReader.open(source)) {
            for (Rec rec : r.records()) {
                switch (rec) {
                    case Rec.TickStart s -> ticks.add(s.tick());
                    case Rec.ConnOpen o -> conn(o.conn()).openDue = Recording.due(o.tick(), o.inTick());
                    case Rec.In i -> {
                        Conn c = conn(i.conn());
                        c.sourceSeen.add(new Seen(c.in.size(), i.outSeen()));
                        c.in.writeBytes(i.bytes());
                        c.sourceOutSeen = Math.max(c.sourceOutSeen, i.outSeen());
                    }
                    case Rec.Out o -> conn(o.conn()).sourceOut += o.bytes().length;
                    case Rec.SessionId id -> conn(id.conn()).sourceSessionId = id.width();
                    case Rec.PeerClose p -> {
                        Conn c = conn(p.conn());
                        if (c.sourceOutAtPeerClose < 0) {
                            c.sourceOutAtPeerClose = c.sourceOut;
                        }
                    }
                    case Rec.Deliver d -> conn(d.conn()).sourceDeliveries.add(d);
                    case Rec.ClientClose c -> conn(c.conn()).closeDue = c.tick();
                    case Rec.Join j -> conn(j.conn()).joinTick = j.tick();
                    case Rec.Host h when h.call().equals("seed") && !h.args().isEmpty() && h.args().getFirst() instanceof Long seed ->
                            seeds.computeIfAbsent(Recording.due(h.tick(), h.inTick()), k -> new ArrayList<>()).add(seed);
                    default -> {}
                }
            }
        }
    }

    /** The keys and nonces a connection's client draws: fixed per source file and connection. */
    private SplittableRandom secrets(int conn) {
        return secrets(conn, "");
    }

    /** {@link #secrets(int)}, apart for each {@code salt}. */
    private SplittableRandom secrets(int conn, String salt) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            md.update(("rev" + version + ":" + source.getFileName() + ":" + conn + salt).getBytes(StandardCharsets.UTF_8));
            return new SplittableRandom(ByteBuffer.wrap(md.digest()).getLong());
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private void translate(Conn c, Client235.Rsa rsa) {
        byte[] src = c.in.toByteArray();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        Isaac isaac = null;
        boolean loggedIn = false;
        int at = 0;
        while (at + 2 <= src.length) {
            int length = ((src[at] & 0xFF) << 8) | (src[at + 1] & 0xFF);
            if (length < 1 || at + 2 + length > src.length) {
                break;
            }
            int opcode = src[at + 2] & 0xFF;
            byte[] payload = Arrays.copyOfRange(src, at + 3, at + 2 + length);
            at += 2 + length;
            if (!loggedIn) {
                if (opcode == Client235.LOGIN) {
                    loggedIn = true;
                    CustomLogin login = CustomLogin.parse(payload, rsa);
                    SplittableRandom random = secrets(c.source);
                    c.username = login.username();
                    if (retro()) {
                        int op = login.reconnecting() ? Client69.RELOGIN : Client69.LOGIN;
                        out.writeBytes(Client69.frame(op, Client69.loginPayload(version, login.username(), login.password())));
                        c.sent.add(new Sent(op, at, out.size()));
                    } else if (clear()) {
                        int op = login.reconnecting() ? Client177.RELOGIN : Client177.LOGIN;
                        int source = c.source;
                        c.sessionLogin = session -> Client235.frame(op, Client177.loginPayload(version, login.username(), login.password(),
                                session, secrets(source, ":" + session), rsa));
                        c.sessionLoginStart = out.size();
                        out.writeBytes(c.sessionLogin.apply(0));
                        c.sent.add(new Sent(op, at, out.size()));
                    } else if (legacy()) {
                        int[] keys = new int[4];
                        for (int i = 0; i < keys.length; i++) {
                            keys[i] = random.nextInt();
                        }
                        c.keys = keys;
                        out.writeBytes(Client203.sessionIdRequest(login.username()));
                        c.sessionRequestEnd = out.size();
                        c.sent.add(new Sent(Client203.SESSION_ID_REQUEST, 0, out.size()));
                        int op = login.reconnecting() ? Client203.RELOGIN : Client203.LOGIN;
                        out.writeBytes(Client235.frame(op, Client203.loginPayload(login.reconnecting(), version, login.username(),
                                login.password(), keys, random.nextInt(), rsa)));
                        c.sent.add(new Sent(op, at, out.size()));
                    } else {
                        Client235.Secrets s = Client235.Secrets.draw(random);
                        c.keys = s.keys();
                        out.writeBytes(Client235.frame(Client235.LOGIN,
                                Client235.loginPayload(login.reconnecting(), login.username(), login.password(), s, rsa)));
                        c.sent.add(new Sent(Client235.LOGIN, at, out.size()));
                    }
                    c.loginEnd = out.size();
                    isaac = c.keys == null ? null : new Isaac(c.keys);
                } else {
                    drop(c, opcode == CONFIG_REQUEST ? "19 config request" : opcode + " before login");
                }
                continue;
            }
            Packet p = translate(opcode, payload);
            if (p.dropped() == null && legacy()) {
                p = Legacy.translate(version, opcode, p.payload(), payload);
            } else if (p.dropped() == null && clear()) {
                p = Client177.translate(version, opcode, p.payload(), payload, words);
            } else if (p.dropped() == null && retro()) {
                p = Client69.translate(version, opcode, p.payload(), payload);
            }
            String command = opcode == COMMAND ? new String(line(ByteBuffer.wrap(payload)), StandardCharsets.ISO_8859_1) : null;
            if (p.dropped() != null) {
                drop(c, p.dropped());
                c.packets.add(new Source(opcode, at, p.dropped(), command));
                continue;
            }
            if (clear() || retro()) {
                out.writeBytes(retro() ? Client69.frame(p.opcode(), p.payload()) : Client235.frame(p.opcode(), p.payload()));
                c.sent.add(new Sent(p.opcode(), at, out.size()));
                c.packets.add(new Source(opcode, at, null, command));
                continue;
            }
            boolean taken = legacy() ? Client203.takenAtFirstDecode(version, Legacy.name(opcode), p.payload().length)
                    : Client235.takenAtFirstDecode(p.opcode(), p.payload().length);
            if (!taken) {
                String why = opcode + " invalid as " + version + " (" + p.payload().length + " B)";
                drop(c, why);
                c.packets.add(new Source(opcode, at, why, command));
                continue;
            }
            out.writeBytes(Client235.frame(isaac, p.opcode(), p.payload()));
            c.sent.add(new Sent(p.opcode(), at, out.size()));
            c.packets.add(new Source(opcode, at, null, command));
        }
        c.bytes = out.toByteArray();
        if (c.sessionRequestEnd >= 0 || c.sessionLogin != null) {
            awaitSessionId(c);
        }
        schedule(c);
    }

    /**
     * Has a legacy connection ask for its session id on the tick it opens and log in {@link #LOGIN_AFTER_OPEN} ticks after
     * at the earliest. Its join moves as far as its login; what it sent after the login keeps its tick, the packets by
     * the moved join held to the tick after it ({@link #schedule}), so the session keeps its place against the world's
     * ticks; its close comes after them.
     */
    static void awaitSessionId(Conn c) {
        long loginTick = Rec.NO_TICK;
        for (Rec.Deliver d : c.sourceDeliveries) {
            if (d.offset() > 0) {
                loginTick = d.tick();
                break;
            }
        }
        if (loginTick == Rec.NO_TICK || c.openDue == Rec.NO_TICK) {
            return;
        }
        long loginAt = c.openDue + LOGIN_AFTER_OPEN;
        c.shift = Math.max(0, loginAt - loginTick);
        if (c.shift > 0) {
            List<Rec.Deliver> moved = new ArrayList<>(c.sourceDeliveries.size());
            for (Rec.Deliver d : c.sourceDeliveries) {
                moved.add(new Rec.Deliver(d.conn(), Math.max(d.tick(), loginAt), d.offset()));
            }
            c.sourceDeliveries.clear();
            c.sourceDeliveries.addAll(moved);
            if (c.joinTick != Rec.NO_TICK) {
                c.joinTick += c.shift;
            }
            if (c.closeDue != Rec.NO_TICK) {
                c.closeDue = Math.max(c.closeDue, c.joinTick != Rec.NO_TICK ? c.joinTick + 1 : loginAt);
            }
        }
    }

    private static void drop(Conn c, String why) {
        c.dropped.merge(why, 1, Integer::sum);
    }

    /**
     * Each source delivery's offset as the end of the last translated frame it covers whole; those before
     * the tick after the join stop at the login's end, and the rest follow on that tick. A legacy connection's
     * session id request goes on its open's tick.
     */
    static void schedule(Conn c) {
        if (c.sessionRequestEnd >= 0 && c.openDue != Rec.NO_TICK) {
            c.deliveries.add(new Delivery(c.openDue, c.sessionRequestEnd));
        }
        long heldTo = -1;
        int next = 0;
        long to = 0;
        for (Rec.Deliver d : c.sourceDeliveries) {
            while (next < c.sent.size() && c.sent.get(next).sourceEnd() <= d.offset()) {
                to = Math.max(to, c.sent.get(next).end());
                next++;
            }
            long due = to;
            if (c.joinTick != Rec.NO_TICK && d.tick() <= c.joinTick && due > c.loginEnd && c.loginEnd >= 0) {
                heldTo = Math.max(heldTo, due);
                due = c.loginEnd;
            }
            c.deliveries.add(new Delivery(d.tick(), due));
        }
        if (heldTo >= 0) {
            c.deliveries.add(new Delivery(c.joinTick + 1, heldTo));
            c.deliveries.sort(Comparator.comparingLong(Delivery::tick));
            for (Sent s : c.sent) {
                if (s.end() > c.loginEnd && s.end() <= heldTo) {
                    c.held++;
                }
            }
        }
    }

    /** A packet's 235 form, or why it has none. */
    record Packet(int opcode, byte[] payload, String dropped) {

        static Packet of(int opcode, byte[] payload) {
            return new Packet(opcode, payload, null);
        }

        static Packet drop(int opcode, String why) {
            return new Packet(opcode, null, opcode + " " + why);
        }
    }

    /** One post-login custom packet in its 235 form (PayloadCustomParser.java:463-1069 to Payload235Parser.java:308-731). */
    static Packet translate(int opcode, byte[] p) {
        ByteBuffer b = ByteBuffer.wrap(p);
        ByteArrayOutputStream o = new ByteArrayOutputStream(p.length + 4);
        switch (opcode) {
            // The same layout both ways.
            // The client shows five options at most and answers only those (Payload235Generator.java:147-151,
            // Payload203Generator.java:152-157, Payload177Generator.java:157-162, Payload69Generator.java:104-110).
            case 116 -> {
                return p.length == 1 && (p[0] & 0xFF) >= MENU_OPTIONS_SHOWN ? Packet.drop(opcode, "option " + (p[0] & 0xFF) + " past the five shown")
                        : Packet.of(opcode, p);
            }
            case 67, 16, 187, 31, 102, 59, 29, 176, 77, 8, 197, 14, 127, 153, 202, 190, 171, 165, 103, 142, 135, 113, 91,
                    170, 169, 137, 136, 79, 115, 166, 236, 221, 55, 230, 104, 60, 254, 216, 64, 212, 84, 247 -> {
                return Packet.of(opcode, p);
            }
            // The custom form adds the ironman mode and the one-xp flag (PayloadCustomParser.java:487-500).
            case 235 -> {
                return p.length < 8 ? Packet.drop(opcode, "short appearance") : Packet.of(opcode, Arrays.copyOf(p, 8));
            }
            // A name as a newline-ended string (Packet.java:160-166) becomes a zero-padded one.
            case 132, 195, 167, 241, 38 -> {
                Client235.zeroPadded(o, line(b));
                return Packet.of(opcode, o.toByteArray());
            }
            case 218 -> {
                Client235.zeroPadded(o, line(b));
                o.writeBytes(rest(b));
                return Packet.of(opcode, o.toByteArray());
            }
            case 206 -> {
                Client235.zeroPadded(o, line(b));
                o.writeBytes(rest(b));
                return Packet.of(opcode, o.toByteArray());
            }
            // 235 sends a delay byte, which the server does not use (SleepHandler.java:22), before the word.
            case 45 -> {
                o.write(0);
                Client235.zeroPadded(o, line(b));
                return Packet.of(opcode, o.toByteArray());
            }
            // Spells: the custom client puts the spell first, 235 last (Payload235Parser.java:469-492).
            case 50, 229, 4, 180, 99, 249, 158 -> {
                if (p.length < 2) {
                    return Packet.drop(opcode, "short spell");
                }
                o.write(p, 2, p.length - 2);
                o.write(p, 0, 2);
                return Packet.of(opcode, o.toByteArray());
            }
            // The ground item's id and the inventory slot, swapped (Payload235Parser.java:396-402).
            case 53 -> {
                if (p.length != 8) {
                    return Packet.drop(opcode, "unexpected length");
                }
                o.write(p, 0, 4);
                o.write(p, 6, 2);
                o.write(p, 4, 2);
                return Packet.of(opcode, o.toByteArray());
            }
            // A slot of -1 names an equipped item, which 235 cannot (PayloadCustomParser.java:596-607).
            case 161 -> {
                if (p.length < 7) {
                    return Packet.drop(opcode, "short");
                }
                if (b.getShort(5) == -1) {
                    return Packet.drop(opcode, "on an equipped item");
                }
                return Packet.of(opcode, Arrays.copyOf(p, 7));
            }
            // 235 sends the inventory slot only: no amount, no equipment slot, the first command
            // (ItemActionHandler.java:20-56, PayloadCustomParser.java:637-656).
            case 90 -> {
                if (p.length < 7) {
                    return Packet.drop(opcode, "short");
                }
                short index = b.getShort(0);
                int command = p[p.length - 1];
                if (index == -1) {
                    return Packet.drop(opcode, "on an equipped item");
                }
                if (command != 0) {
                    return Packet.drop(opcode, "command " + command);
                }
                return Packet.of(opcode, Arrays.copyOf(p, 2));
            }
            case 246 -> {
                if (p.length < 2) {
                    return Packet.drop(opcode, "short");
                }
                if (b.getShort(0) == -1) {
                    return Packet.drop(opcode, "an equipped item");
                }
                return Packet.of(opcode, Arrays.copyOf(p, 2));
            }
            // 235 has no noted flag per item (Payload235Parser.java:503-512, 530-539).
            case 33, 46 -> {
                if (p.length < 1) {
                    return Packet.drop(opcode, "empty offer");
                }
                int count = p[0];
                o.write(count);
                for (int i = 0; i < count && 1 + i * 8 + 8 <= p.length; i++) {
                    o.write(p, 1 + i * 8, 6);
                }
                return Packet.of(opcode, o.toByteArray());
            }
            // 235 has no noted flag, and ends with a constant the server does not read (Payload235Parser.java:367-374).
            case 22, 23 -> {
                if (p.length < 6) {
                    return Packet.drop(opcode, "short");
                }
                o.write(p, 0, 6);
                int magic = opcode == 22 ? BANK_WITHDRAW_MAGIC : BANK_DEPOSIT_MAGIC;
                o.writeBytes(ByteBuffer.allocate(4).putInt(magic).array());
                return Packet.of(opcode, o.toByteArray());
            }
            // 235 changes the camera, the mouse buttons and the sounds; the rest are the custom client's.
            case 111 -> {
                if (p.length != 2) {
                    return Packet.drop(opcode, "unexpected length");
                }
                int setting = p[0];
                return setting == 0 || setting == 2 || setting == 3 ? Packet.of(opcode, p) : Packet.drop(opcode, "custom setting " + setting);
            }
            // The custom client's own (PayloadCustomParser.java:24-304): bank-all and presets, equipment, the
            // interface options, the second NPC command, delayed ignores, the black hole, NPC definitions.
            case 24, 26, 27, 28, 168, 172, 173, 199, 203, 194, 86, 89 -> {
                return Packet.drop(opcode, "custom only");
            }
            // Security settings: plain strings on the custom client, RSA blocks on 235 (Payload235Parser.java:574-686).
            case 25, 208, 253, 196 -> {
                return Packet.drop(opcode, "security settings");
            }
            default -> {
                return Packet.drop(opcode, "unknown");
            }
        }
    }

    /** Bytes up to a newline or the end, past the newline (Packet.java:160-166). */
    static byte[] line(ByteBuffer b) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        while (b.hasRemaining()) {
            byte x = b.get();
            if (x == 10) {
                break;
            }
            o.write(x);
        }
        return o.toByteArray();
    }

    static byte[] rest(ByteBuffer b) {
        byte[] r = new byte[b.remaining()];
        b.get(r);
        return r;
    }

    /** The custom login (LoginPacketHandler.java:473-504): reconnect byte, version, username, the password's RSA block. */
    record CustomLogin(boolean reconnecting, int version, String username, String password) {

        static CustomLogin parse(byte[] payload, Client235.Rsa rsa) {
            ByteBuffer b = ByteBuffer.wrap(payload);
            boolean reconnecting = b.get() == 1;
            int version = b.getInt();
            String username = new String(line(b), StandardCharsets.UTF_8).trim();
            String password;
            if (version < 10010 || version == 10069) {
                password = new String(line(b), StandardCharsets.UTF_8).trim();
            } else {
                int encryption = b.get();
                if (encryption == 0) {
                    password = new String(line(b), StandardCharsets.UTF_8).trim();
                } else if (encryption == 1) {
                    byte[] block = new byte[b.getShort() & 0xFFFF];
                    b.get(block);
                    byte[] plain = rsa.decrypt(block);
                    password = new String(plain, 0, Math.min(20, plain.length), StandardCharsets.UTF_8).trim();
                } else {
                    throw new IllegalArgumentException("login encryption " + encryption);
                }
            }
            return new CustomLogin(reconnecting, version, username, password);
        }
    }

    /** Packets kept and dropped, over every connection. */
    Map<String, Integer> droppedTotals() {
        TreeMap<String, Integer> m = new TreeMap<>();
        for (Conn c : conns.values()) {
            c.dropped.forEach((k, v) -> m.merge(k, v, Integer::sum));
        }
        return m;
    }

    int translatedCount() {
        return conns.values().stream().mapToInt(c -> c.sent.size()).sum();
    }

    int heldCount() {
        return conns.values().stream().mapToInt(c -> c.held).sum();
    }

    int droppedConns() {
        return (int) conns.values().stream().filter(c -> !c.kept()).count();
    }
}
