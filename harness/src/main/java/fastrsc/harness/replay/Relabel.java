package fastrsc.harness.replay;

import fastrsc.harness.compare.Finding;
import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;

/**
 * The relabel replay (docs/hosted-engine.md §4, design §6 test R): a recording replayed with a chosen set of its players
 * played as hosted seats on one in-memory engine link instead of their recorded sockets. Each seat takes its connection's
 * accept ordinal where the socket was accepted, logs in with a hosted token where the socket sent its login, and is sent
 * the socket's recorded packets, each tick's in order, which the world reads when it handles them into the command that
 * reads as the same record ({@code Packets.relabelled}). The rest of the recording replays as ever.
 *
 * <p>A seat's token opens only an account that exists, and only as a success: a login the recording refused, and one
 * that makes the account, log the seat in with the socket's own recorded login packet instead (a recorded login), its
 * session id drawn and its login made as the socket's were, the seat's player then hosted as a token's is.
 *
 * <p>What it checks, beside the replay's own comparison of every other connection's bytes and the digest (less the
 * {@code session-id} draws once a token seat, which makes none, has opened): each seat's login answer and close as its
 * socket's were, each tick's records carrying what the custom client reads of the socket's recorded bytes of the tick
 * ({@code HostedFacts}), and every packet read as a command. A packet no command reads into, or a token login that
 * differs from the recorded one, fails the replay unless its kind is allowed with a reason ({@link Config#allowed}); one
 * the world reads as nothing, which its engine would not send, is counted.
 *
 * <p>Only custom clients are relabelled: a seat speaks the custom family; the stock-protocol logins are counted.
 */
public final class Relabel {

    /** The hosted engine link's protocol, which its HELLO says (the server's {@code EngineFrames.PROTOCOL}). */
    public static final int PROTOCOL = 11;

    /** The custom client's login opcode. */
    private static final int LOGIN = 0;
    private static final String SESSION_ID = "session-id";

    /**
     * Which players are relabelled, among the recording's custom clients in the order of their first connection: those
     * named, every other one (the first, the third, …), or each with probability {@code fraction} under {@code seed}.
     */
    public record Selection(Set<String> names, boolean everyOther, double fraction, long seed) {

        /** {@code every-other}, {@code fraction=<p>} or a comma-separated list of names; {@code seed} for a fraction. */
        public static Selection parse(String text, long seed) {
            if (text.equals("every-other")) {
                return new Selection(Set.of(), true, 0, seed);
            }
            if (text.startsWith("fraction=")) {
                double p = Double.parseDouble(text.substring("fraction=".length()));
                if (!(p >= 0 && p <= 1)) {
                    throw new IllegalArgumentException("a fraction from 0 to 1: " + text);
                }
                return new Selection(Set.of(), false, p, seed);
            }
            Set<String> names = new LinkedHashSet<>();
            for (String n : text.split(",")) {
                if (!n.isBlank()) {
                    names.add(n.strip().toLowerCase(java.util.Locale.ROOT));
                }
            }
            if (names.isEmpty()) {
                throw new IllegalArgumentException("no player named: " + text);
            }
            return new Selection(names, false, 0, seed);
        }

        List<String> pick(List<String> players) {
            List<String> out = new ArrayList<>();
            Random r = new Random(seed);
            for (int i = 0; i < players.size(); i++) {
                String p = players.get(i);
                boolean take = everyOther ? i % 2 == 0 : names.isEmpty() ? r.nextDouble() < fraction : names.contains(p.toLowerCase(java.util.Locale.ROOT));
                if (take) {
                    out.add(p);
                }
            }
            return out;
        }

        @Override
        public String toString() {
            return everyOther ? "every-other" : names.isEmpty() ? "fraction=" + fraction + " seed " + seed : String.join(",", names);
        }
    }

    /**
     * @param allowed what a seat may fail to send without failing the replay, each with its reason: {@code op<N>} a packet
     *     of opcode N that no command reads into (it is handled as the custom client's packet, so the replay goes on), and
     *     {@code login-version}, {@code login-uid}, {@code login-limits}, {@code login-reconnect} a login whose field differs
     *     from the seat's (the seat logs in with its own)
     * @param interests what every seat's bot cares about (its OPEN's, docs/hosted-engine.md §8): a seat's records of an
     *     interest it has not are the server's to leave out, and the socket's are not held to it
     */
    public record Config(Selection selection, Map<String, String> allowed, int interests) {

        /** Every seat's bot caring about everything. */
        public Config(Selection selection, Map<String, String> allowed) {
            this(selection, allowed, ALL_INTERESTS);
        }

        /** The interests of {@code --relabel-interests}: a number, or names joined by commas ({@link #INTERESTS}), or none. */
        public static int interests(String text) {
            if (text.equals("none")) {
                return 0;
            }
            if (text.matches("\\d+|0x[0-9a-fA-F]+")) {
                int i = Integer.decode(text);
                if (i < 0 || i > ALL_INTERESTS) {
                    throw new IllegalArgumentException("interests are 0 to " + ALL_INTERESTS + ": " + text);
                }
                return i;
            }
            int i = 0;
            for (String name : text.split(",")) {
                int k = INTERESTS.indexOf(name);
                if (k < 0) {
                    throw new IllegalArgumentException("no interest " + name + "; the interests are " + String.join(", ", INTERESTS));
                }
                i |= 1 << k;
            }
            return i;
        }

        /** {@code key=reason}. */
        public static Map.Entry<String, String> allowance(String text) {
            int eq = text.indexOf('=');
            if (eq <= 0 || eq == text.length() - 1) {
                throw new IllegalArgumentException("an allowance is <kind>=<reason>: " + text);
            }
            String key = text.substring(0, eq);
            if (!key.matches("op\\d{1,3}|login-(version|uid|limits|reconnect)")) {
                throw new IllegalArgumentException("no such kind to allow: " + key);
            }
            return Map.entry(key, text.substring(eq + 1));
        }
    }

    /** The interests by bit (docs/hosted-engine.md §8). */
    public static final List<String> INTERESTS = List.of("players", "npcs", "ground", "chat", "fx", "social", "requests", "feeds");
    public static final int ALL_INTERESTS = 0xFF;

    /**
     * The interest of a record by its fact's kind ({@code HostedGenerator.interestOf}): what a seat whose bot has not
     * that interest is not written.
     */
    static int interestOf(String kind) {
        return switch (kind) {
            case "PRIVATE_MESSAGE", "PRIVATE_MESSAGE_SENT" -> 1 << 3;
            case "BUBBLE" -> 1 << 4;
            case "PARTY", "PARTY_LEAVE", "PARTY_INVITE", "PARTY_SETTINGS", "PARTY_LIST", "CLAN", "CLAN_LEAVE", "CLAN_INVITE",
                    "CLAN_SETTINGS", "CLAN_LIST" -> 1 << 5;
            case "TRADE_OPEN", "TRADE_OFFERS", "TRADE_ACCEPTED", "TRADE_CONFIRM", "TRADE_CLOSE", "DUEL_OPEN", "DUEL_OFFER", "DUEL_RULES",
                    "DUEL_ACCEPTED", "DUEL_CONFIRM", "DUEL_CLOSE" -> 1 << 6;
            case "KILL_FEED" -> 1 << 7;
            default -> 0;
        };
    }

    /** A connection played as a seat. */
    private static final class Seat {
        final int conn;
        final int id;
        final String player;
        final String token;
        /** It logs in with its socket's recorded login packet, not a token: why, or null. */
        final String recordedLogin;
        /** The inbound bytes not yet sent on, from {@link #inAt}. */
        final ByteArrayOutputStream pending = new ByteArrayOutputStream();
        long inAt;
        boolean loggedIn;
        /** The tick whose frame carried its login's answer, or {@link Rec#NO_TICK}. */
        long opened = Rec.NO_TICK;
        boolean closed;
        FrameIndex outFrames;
        final ByteArrayOutputStream records = new ByteArrayOutputStream();
        /** Ticks whose records wait for the socket's session id to frame its bytes: the tick, then its records. */
        final List<Map.Entry<Long, byte[]>> waiting = new ArrayList<>();
        Integer answer;
        boolean refused;
        boolean closedByWorld;
        boolean closeChecked;

        Seat(int conn, int id, String player, String recordedLogin) {
            this.conn = conn;
            this.id = id;
            this.player = player;
            this.recordedLogin = recordedLogin;
            this.token = String.format("Relabel%013d", conn);
        }
    }

    private final Config config;
    private final Recording scanned;
    private final TargetServer target;
    /** Told the RNG purpose a token seat draws none of where its socket did. */
    private final java.util.function.Consumer<String> ignorePurpose;
    /** The chosen players' connections, by conn, with their players. */
    private final Map<Integer, String> chosen = new TreeMap<>();
    /** The chosen connections whose login the recording refused. */
    private final Set<Integer> refusedLogins = new java.util.HashSet<>();
    /** The chosen connections whose login named the account by a name taken from it. */
    private final Set<Integer> formerNames = new java.util.HashSet<>();
    private final List<String> players;
    private final List<String> picked;
    private final Map<Integer, Seat> seats = new TreeMap<>();
    private final Map<Integer, Seat> byId = new TreeMap<>();
    private final Map<String, Integer> recordedLogins = new TreeMap<>();
    private final Map<String, Integer> allowedSeen = new TreeMap<>();
    private final Map<Integer, Integer> dropped = new TreeMap<>();
    private final Map<Integer, Integer> nothing = new TreeMap<>();
    private int link;
    private int world;
    /** The world's join on the link, which the WELCOME gave and its COMMANDS carry. */
    private int join;
    private final ByteArrayOutputStream fromLink = new ByteArrayOutputStream();
    private long packets;
    private long factTicks;
    private long facts;
    private long stockConns;

    Relabel(Config config, Recording scanned, TargetServer target, java.util.function.Consumer<String> ignorePurpose) {
        this.config = config;
        this.scanned = scanned;
        this.target = target;
        this.ignorePurpose = ignorePurpose;
        Map<Integer, Login.Seen> logins = logins(scanned);
        List<String> custom = new ArrayList<>();
        for (Login.Seen l : logins.values()) {
            if (!l.custom()) {
                stockConns++;
            } else if (!custom.contains(l.username())) {
                custom.add(l.username());
            }
        }
        this.players = List.copyOf(custom);
        this.picked = config.selection().pick(custom);
        for (Map.Entry<Integer, Login.Seen> e : logins.entrySet()) {
            Login.Seen l = e.getValue();
            if (!l.custom() || !picked.contains(l.username())) {
                continue;
            }
            if ((l.response() & 0x40) == 0) {
                refusedLogins.add(e.getKey());
            } else if (!l.typed().equalsIgnoreCase(l.username())) {
                formerNames.add(e.getKey());
            }
            chosen.put(e.getKey(), l.username());
        }
    }

    /**
     * Each connection's login, by conn: its LOGIN record's, with the name its login packet typed, or, in a recording that
     * has none (a deployment's), what its bytes show: a custom client's first packet, its login, and the byte after its
     * session id, the answer.
     */
    private static Map<Integer, Login.Seen> logins(Recording r) {
        int width = FrameIndex.OutInfo.CUSTOM.sessionIdWidth();
        Map<Integer, ByteArrayOutputStream> in = new TreeMap<>();
        Map<Integer, ByteArrayOutputStream> sent = new TreeMap<>();
        Set<Integer> waiting = new java.util.HashSet<>();
        for (ConnLog c : r.conns().values()) {
            if (c.client() == FrameIndex.ClientKind.CUSTOM) {
                waiting.add(c.conn);
            }
        }
        try (fastrsc.harness.rrec.RrecReader reader = fastrsc.harness.rrec.RrecReader.open(r.path())) {
            for (java.util.Iterator<Rec> it = reader.records().iterator(); it.hasNext() && !waiting.isEmpty();) {
                switch (it.next()) {
                    case Rec.In i when waiting.contains(i.conn()) -> {
                        ByteArrayOutputStream b = in.computeIfAbsent(i.conn(), c -> new ByteArrayOutputStream());
                        b.writeBytes(i.bytes());
                        if (b.size() >= 2 && b.size() >= 2 + ((b.toByteArray()[0] & 0xFF) << 8 | b.toByteArray()[1] & 0xFF)
                                && sent.getOrDefault(i.conn(), new ByteArrayOutputStream()).size() > width) {
                            waiting.remove(i.conn());
                        }
                    }
                    case Rec.Out o when waiting.contains(o.conn()) -> {
                        ByteArrayOutputStream b = sent.computeIfAbsent(o.conn(), c -> new ByteArrayOutputStream());
                        if (b.size() <= width) {
                            b.writeBytes(o.bytes());
                        }
                    }
                    default -> {
                    }
                }
            }
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        Map<Integer, Login.Seen> out = new TreeMap<>();
        boolean recorded = r.conns().values().stream().anyMatch(c -> c.login() != null);
        for (ConnLog c : r.conns().values()) {
            boolean custom = c.client() == FrameIndex.ClientKind.CUSTOM;
            byte[] b = in.getOrDefault(c.conn, new ByteArrayOutputStream()).toByteArray();
            Login typed = custom && b.length >= 3 && (b[2] & 0xFF) == LOGIN
                    ? Login.parse(Arrays.copyOfRange(b, 3, Math.min(b.length, 2 + ((b[0] & 0xFF) << 8 | b[1] & 0xFF))))
                    : null;
            if (recorded) {
                if (c.login() != null) {
                    out.put(c.conn, new Login.Seen(c.username(), typed != null ? typed.username : c.username(), custom,
                            c.login().response()));
                }
                continue;
            }
            byte[] o = sent.getOrDefault(c.conn, new ByteArrayOutputStream()).toByteArray();
            if (typed != null && o.length > width) {
                out.put(c.conn, new Login.Seen(typed.username, typed.username, true, o[width] & 0xFF));
            }
        }
        return out;
    }

    /** Opens the link and says HELLO: the world serves it from its WELCOME, before the first connection. */
    void start() {
        link = target.engineRelabelOpen();
        write(frame(1, new byte[] {(byte) (PROTOCOL >> 8), (byte) PROTOCOL}));
        ByteBuffer b = ByteBuffer.wrap(read());
        int len = b.getInt();
        if (b.get() != 1) {
            throw new IllegalStateException("the relabel link's first frame is no WELCOME");
        }
        b.getShort();
        if ((b.getShort() & 0xFFFF) != 1) {
            throw new IllegalStateException("the relabel link serves other than one world");
        }
        world = b.getShort() & 0xFFFF;
        b.getInt();
        join = b.getInt();
        b.position(4 + len);
        fromLink.write(b.array(), b.position(), b.remaining());
    }

    /** Whether {@code conn} plays as a seat. */
    boolean has(int conn) {
        return seats.containsKey(conn);
    }

    /**
     * Where the replay opens {@code open}: a chosen connection plays as a seat, which takes the next accept ordinal now
     * (returned); any other, -1, opens its socket. A token seat's hosted token is kept here.
     */
    int open(Rec.ConnOpen open) {
        String player = chosen.get(open.conn());
        if (player == null) {
            return -1;
        }
        String token = String.format("Relabel%013d", open.conn());
        String why = refusedLogins.contains(open.conn()) ? "a login the recording refused"
                : formerNames.contains(open.conn()) ? "a login by a name taken from the account"
                : !target.hostedToken(player, token) ? "a login that makes the account" : null;
        Seat s = new Seat(open.conn(), seats.size() + 1, player, why);
        if (why != null) {
            recordedLogins.merge(why, 1, Integer::sum);
        } else {
            ignorePurpose.accept(SESSION_ID);
        }
        int ordinal = target.engineRelabelSeat(link, s.id, why != null);
        if (why != null && config.interests() != ALL_INTERESTS) {
            // A seat with no OPEN is told its interests before its player joins.
            write(commands(new Out().u8(6).u32(s.id).u16(2).u16(config.interests()).bytes()));
        }
        seats.put(s.conn, s);
        byId.put(s.id, s);
        return ordinal;
    }

    /**
     * The recorded inbound bytes of {@code conn} up to {@code to}, due before tick {@code k}: its login as the seat's OPEN,
     * each whole packet after it as the seat's. A finding where the login is one the seat cannot make.
     */
    Finding deliver(int conn, long k, long to, ConnLog e) {
        Seat s = seats.get(conn);
        if (to <= s.inAt) {
            return null;
        }
        s.pending.writeBytes(e.in(s.inAt, to));
        s.inAt = to;
        byte[] b = s.pending.toByteArray();
        int at = 0;
        Finding found = null;
        while (b.length - at >= 3) {
            int length = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            if (length < 1) {
                throw new IllegalStateException("conn #" + conn + ": a custom frame of length " + length + " at " + (s.inAt - b.length + at));
            }
            if (b.length - at < length + 2) {
                break;
            }
            int opcode = b[at + 2] & 0xFF;
            byte[] payload = Arrays.copyOfRange(b, at + 3, at + 2 + length);
            at += length + 2;
            if (!s.loggedIn && s.recordedLogin == null) {
                s.loggedIn = true;
                Finding f = login(s, k, opcode, payload);
                if (f != null && found == null) {
                    found = f;
                }
                continue;
            }
            packets++;
            if (!target.engineRelabel(link, s.id, opcode, payload)) {
                dropped.merge(opcode, 1, Integer::sum);
            }
        }
        s.pending.reset();
        s.pending.write(b, at, b.length - at);
        return found;
    }

    /** The seat's OPEN in place of the recorded login; a finding for each field the seat's login differs in, unless allowed. */
    private Finding login(Seat s, long k, int opcode, byte[] payload) {
        Finding found = null;
        if (opcode != LOGIN) {
            found = new Finding.Relabel(s.conn, k, s.player, "login", "the custom client's login (opcode 0)", "opcode " + opcode);
        } else {
            byte[] mine = target.engineSeatLogin(s.player, s.token);
            Login recorded = Login.parse(payload);
            Login seat = Login.parse(Arrays.copyOfRange(mine, 3, mine.length));
            Map<String, String[]> differ = new LinkedHashMap<>();
            if (recorded.reconnecting != seat.reconnecting) {
                differ.put("login-reconnect", new String[] {"" + recorded.reconnecting, "" + seat.reconnecting});
            }
            if (recorded.version != seat.version) {
                differ.put("login-version", new String[] {"" + recorded.version, "" + seat.version});
            }
            if (recorded.uid != seat.uid) {
                differ.put("login-uid", new String[] {"" + recorded.uid, "" + seat.uid});
            }
            if (!Arrays.equals(recorded.limits, seat.limits)) {
                differ.put("login-limits", new String[] {java.util.HexFormat.of().formatHex(recorded.limits),
                        java.util.HexFormat.of().formatHex(seat.limits)});
            }
            for (Map.Entry<String, String[]> d : differ.entrySet()) {
                if (config.allowed().containsKey(d.getKey())) {
                    allowedSeen.merge(d.getKey(), 1, Integer::sum);
                } else if (found == null) {
                    found = new Finding.Relabel(s.conn, k, s.player, d.getKey().replace('-', ' ') + " (a seat logs in as its world's)",
                            d.getValue()[0], d.getValue()[1]);
                }
            }
        }
        byte[] body = new Out().str(s.player).str(s.token).str("").u16(config.interests()).bytes();
        write(commands(new Out().u8(1).u32(s.id).u16(body.length).raw(body).bytes()));
        return found;
    }

    /**
     * The custom client's login packet's fields (LoginPacketHandler.java:476-535): the plain one a bot channel sends
     * (BotTransport.loginFrame), whose password is a line, or the client's, whose password and details are RSA blocks.
     */
    private record Login(String username, int reconnecting, int version, long uid, byte[] limits) {

        /** A connection's login as the recording shows it: the account's name, the name typed, the family, the answer. */
        record Seen(String username, String typed, boolean custom, int response) {}

        static Login parse(byte[] p) {
            ByteBuffer b = ByteBuffer.wrap(p);
            int reconnecting = b.get() & 0xFF;
            int version = b.getInt();
            String username = line(b);
            if (b.hasRemaining() && b.get(b.position()) == 1) {
                b.get();
                for (int block = 0; block < 2 && b.remaining() >= 2; block++) {
                    b.position(Math.min(b.limit(), b.position() + 2 + (b.getShort() & 0xFFFF)));
                }
            } else {
                if (version >= 10010 && version != 10069 && b.hasRemaining() && b.get(b.position()) == 0) {
                    b.get();
                }
                line(b);
            }
            long uid = b.remaining() >= 8 ? b.getLong() : 0;
            byte[] limits = new byte[b.remaining()];
            b.get(limits);
            return new Login(username, reconnecting, version, uid, limits);
        }

        private static String line(ByteBuffer b) {
            int start = b.position();
            while (b.hasRemaining() && b.get() != '\n') {
                // to the line's end
            }
            int end = b.position() > start && b.get(b.position() - 1) == '\n' ? b.position() - 1 : b.position();
            return new String(b.array(), b.arrayOffset() + start, end - start, StandardCharsets.ISO_8859_1).strip();
        }
    }

    /** The recorded client closed {@code conn}: its seat's CLOSE. */
    void close(int conn) {
        Seat s = seats.get(conn);
        if (s.closed) {
            return;
        }
        s.closed = true;
        write(commands(new Out().u8(2).u32(s.id).u16(0).bytes()));
    }

    /**
     * After tick {@code k}: the link's frame read, each seat's login answer, close and records held to its connection's
     * recording, and the packets no command read into.
     */
    void afterTick(long k, Map<Integer, ConnLog> expected, List<Finding> findings) {
        readFrames(k, findings);
        for (String miss : target.engineRelabelMisses()) {
            String[] m = miss.split(" ", 4);
            if (m[3].equals("reads as nothing")) {
                // The world takes nothing from it, so its engine would send nothing: handled as the packet all the same.
                nothing.merge(Integer.parseInt(m[2]), 1, Integer::sum);
                continue;
            }
            String key = "op" + m[2];
            if (config.allowed().containsKey(key)) {
                allowedSeen.merge(key, 1, Integer::sum);
                continue;
            }
            int conn = seats.values().stream().filter(s -> s.player.equalsIgnoreCase(m[1]) && !s.closedByWorld).mapToInt(s -> s.conn)
                    .findFirst().orElse(-1);
            findings.add(new Finding.Relabel(conn, Long.parseLong(m[0]), m[1], "packet " + m[2], "a command that reads into its record", m[3]));
        }
        for (Seat s : seats.values()) {
            ConnLog e = expected.get(s.conn);
            if (s.opened == Rec.NO_TICK && s.answer != null) {
                s.opened = k;
                if (e.login() != null && e.login().response() != s.answer) {
                    findings.add(new Finding.Relabel(s.conn, k, s.player, "login answer", "" + e.login().response(), "" + s.answer));
                }
            }
            if (e.login() != null && e.loginTick() == k && s.answer == null) {
                findings.add(new Finding.Relabel(s.conn, k, s.player, "login answer", "" + e.login().response(), "none yet"));
            }
            if (s.opened != Rec.NO_TICK && !s.refused) {
                s.waiting.add(Map.entry(k, s.records.toByteArray()));
                // A session id sent by its timer may come after the login's answer: its width frames the socket's bytes.
                ConnLog whole = scanned.conns().get(s.conn);
                if (s.outFrames != null || e.sessionId() != null || whole == null || whole.sessionId() == null) {
                    for (Map.Entry<Long, byte[]> w : s.waiting) {
                        compareFacts(s, e, w.getKey(), w.getValue(), findings);
                    }
                    s.waiting.clear();
                }
            }
            s.records.reset();
            closeCheck(s, e, k, findings);
        }
    }

    /**
     * The world's close of the seat against the server's recorded close of its socket: the same tick, or the next, as
     * the seat's close made after its tick's frame went is told in the next one. A client's close in the tick the world
     * closes it may have come either side of the world's, as a socket's close after its refused login's answer.
     */
    private static void closeCheck(Seat s, ConnLog e, long k, List<Finding> findings) {
        if (s.closeChecked) {
            return;
        }
        Rec.ServerClose sc = e.serverClose();
        Rec.ClientClose cc = e.clientClose();
        boolean worldCloses = sc != null && (cc == null || sc.tick() < cc.tick());
        if (s.closedByWorld) {
            s.closeChecked = true;
            boolean clientClosesNow = cc != null && cc.tick() >= k - 1 && cc.tick() <= k;
            if (!worldCloses && !s.closed && !clientClosesNow) {
                findings.add(new Finding.Relabel(s.conn, k, s.player, "server close", "none", "at tick " + k));
            } else if (worldCloses && (k < sc.tick() || k > sc.tick() + 1)) {
                findings.add(new Finding.Relabel(s.conn, k, s.player, "server close", "at tick " + sc.tick(), "at tick " + k));
            }
        } else if (worldCloses && k > sc.tick() + 1 && !s.closed) {
            s.closeChecked = true;
            findings.add(new Finding.Relabel(s.conn, k, s.player, "server close", "at tick " + sc.tick(), "none by tick " + k));
        }
    }

    /** The seats' records and controls of the link's TICK frames since the last read. */
    private void readFrames(long k, List<Finding> findings) {
        fromLink.writeBytes(read());
        byte[] all = fromLink.toByteArray();
        ByteBuffer b = ByteBuffer.wrap(all);
        while (b.remaining() >= 4 && b.remaining() >= 4 + b.getInt(b.position())) {
            int length = b.getInt();
            int end = b.position() + length;
            int type = b.get() & 0xFF;
            if (type == 3) {
                byte[] why = new byte[b.getShort() & 0xFFFF];
                b.get(why);
                throw new IllegalStateException("the world closed the relabel link: " + new String(why, StandardCharsets.UTF_8));
            }
            if (type == 2) {
                b.getShort();
                b.getInt();
                for (int n = b.getShort() & 0xFFFF; n > 0; n--) {
                    int id = b.getInt();
                    b.position(b.position() + 7);
                    byte[] r = new byte[b.getInt()];
                    b.get(r);
                    Seat s = byId.get(id);
                    if (s != null) {
                        s.records.writeBytes(r);
                    }
                }
                for (int n = b.getShort() & 0xFFFF; n > 0; n--) {
                    int kind = b.get() & 0xFF;
                    Seat s = byId.get(b.getInt());
                    int code = b.get() & 0xFF;
                    if (s == null) {
                        continue;
                    }
                    switch (kind) {
                        case 1 -> s.answer = code;
                        case 2 -> {
                            s.answer = code;
                            s.refused = true;
                            s.closedByWorld = true;
                        }
                        case 3 -> s.closedByWorld = true;
                        default -> throw new IllegalStateException("a control of kind " + kind + " at tick " + k);
                    }
                }
            }
            b.position(end);
        }
        fromLink.reset();
        fromLink.write(all, b.position(), b.remaining());
    }

    /** The seat's records of tick {@code k} against what the custom client reads of the socket's recorded bytes of it. */
    private void compareFacts(Seat s, ConnLog e, long k, byte[] records, List<Finding> findings) {
        if (s.outFrames == null) {
            if (e.out().base() > 0) {
                throw new IllegalStateException("conn #" + s.conn + ": its first " + e.out().base() + " outbound bytes were let go");
            }
            s.outFrames = FrameIndex.outbound(e.outInfo());
        }
        FrameIndex.OutInfo info = e.outInfo();
        s.outFrames.learn(info.client(), info.isaacKeys(), info.version());
        s.outFrames.extend(e.out(), false);
        ConnLog.Segment seg = e.segment(k);
        ByteArrayOutputStream custom = new ByteArrayOutputStream();
        for (Frame f : s.outFrames.frames(e.out(), seg.end(), seg.start(), seg.end())) {
            if (f.kind == Frame.Kind.FRAME) {
                custom.writeBytes(f.bytes());
            }
        }
        s.outFrames.release(e.out().base());
        List<String> want = new ArrayList<>();
        try {
            for (String fact : target.engineFacts(custom.toByteArray(), true)) {
                int interest = interestOf(tokens(fact).getFirst());
                if (interest == 0 || (config.interests() & interest) != 0) {
                    want.add(fact);
                }
            }
        } catch (RuntimeException x) {
            // A packet no record carries: the seat cannot be told it.
            findings.add(new Finding.Relabel(s.conn, k, s.player, "the socket's packets", "each one a seat's record reads", Failures.describe(x)));
            return;
        }
        List<String> got = new ArrayList<>();
        for (String fact : target.engineFacts(records, false)) {
            // Which NPCs the world hides from the player: a seat's alone, the custom client's view leaves them out. Its
            // bot's memory and its character's saves: a seat's alone too.
            if (!fact.startsWith("HIDDEN_NPCS") && !fact.startsWith("MEMORY") && !fact.startsWith("SAVE")) {
                got.add(fact);
            }
        }
        factTicks++;
        facts += want.size();
        if (want.equals(got)) {
            return;
        }
        int i = 0;
        while (i < Math.min(want.size(), got.size()) && want.get(i).equals(got.get(i))) {
            i++;
        }
        if (i == want.size() || i == got.size()) {
            findings.add(new Finding.Relabel(s.conn, k, s.player, "record " + (i + 1) + " of the tick",
                    i < want.size() ? want.get(i) : "none", i < got.size() ? got.get(i) : "none"));
            return;
        }
        List<String> x = tokens(want.get(i));
        List<String> y = tokens(got.get(i));
        int j = 0;
        while (j < Math.min(x.size(), y.size()) && x.get(j).equals(y.get(j))) {
            j++;
        }
        String what = j == 0 ? "record " + (i + 1) + " of the tick" : x.getFirst() + " (record " + (i + 1) + ") field " + j;
        findings.add(new Finding.Relabel(s.conn, k, s.player, what, j < x.size() ? x.get(j) + " in " + want.get(i) : "none",
                j < y.size() ? y.get(j) + " in " + got.get(i) : "none"));
    }

    /** A fact's tokens: its kind, then each field, a quoted string whole. */
    static List<String> tokens(String fact) {
        List<String> out = new ArrayList<>();
        int i = 0;
        while (i < fact.length()) {
            if (fact.charAt(i) == ' ') {
                i++;
                continue;
            }
            int start = i;
            if (fact.charAt(i) == '"') {
                i++;
                while (i < fact.length() && fact.charAt(i) != '"') {
                    i += fact.charAt(i) == '\\' ? 2 : 1;
                }
                i++;
            } else {
                while (i < fact.length() && fact.charAt(i) != ' ') {
                    i++;
                }
            }
            out.add(fact.substring(start, Math.min(i, fact.length())));
        }
        return out;
    }

    /** What the relabelling did, for the replay's line. */
    String summary() {
        StringBuilder b = new StringBuilder("relabelled ").append(seats.size()).append(" conn(s) of ").append(picked.size()).append(" of ")
                .append(players.size()).append(" custom player(s) (").append(config.selection()).append(")");
        if (!recordedLogins.isEmpty()) {
            b.append("; recorded logins: ");
            recordedLogins.forEach((why, n) -> b.append(n).append(" × ").append(why).append(", "));
            b.setLength(b.length() - 2);
        }
        if (stockConns > 0) {
            b.append("; ").append(stockConns).append(" stock-protocol login(s) left alone");
        }
        b.append("; ").append(packets).append(" packet(s) as commands, ").append(facts).append(" fact(s) over ").append(factTicks)
                .append(" seat-tick(s)");
        if (!nothing.isEmpty()) {
            b.append("; read as nothing, no command needed, by opcode: ").append(nothing);
        }
        if (!dropped.isEmpty()) {
            b.append("; dropped with no player in the world, by opcode: ").append(dropped);
        }
        if (!allowedSeen.isEmpty()) {
            b.append("; allowed: ");
            allowedSeen.forEach((key, n) -> b.append(n).append(" × ").append(key).append(" (").append(config.allowed().get(key)).append("), "));
            b.setLength(b.length() - 2);
        }
        return b.toString();
    }

    /** How many connections played as seats. */
    int relabelled() {
        return seats.size();
    }

    /** What the world wrote since the last read, as the frames its link's wire carries. */
    private byte[] read() {
        byte[] b = target.engineRead(link);
        return b == null ? new byte[0] : target.engineDecode(link, b);
    }

    /** The engine's {@code frame}, on the link's wire. */
    private void write(byte[] frame) {
        target.engineWrite(link, target.engineEncode(link, frame));
    }

    private byte[] commands(byte[] entry) {
        return frame(2, new Out().u16(world).u32(join).u32(1).raw(entry).bytes());
    }

    private static byte[] frame(int type, byte[] body) {
        return new Out().u32(body.length + 1).u8(type).raw(body).bytes();
    }

    /** Big-endian fields, as the link has them (docs/hosted-engine.md §2). */
    private static final class Out {
        private final ByteArrayOutputStream b = new ByteArrayOutputStream();

        Out u8(int v) {
            b.write(v);
            return this;
        }

        Out u16(int v) {
            return u8(v >> 8).u8(v);
        }

        Out u32(int v) {
            return u16(v >>> 16).u16(v);
        }

        Out raw(byte[] x) {
            b.writeBytes(x);
            return this;
        }

        Out str(String s) {
            byte[] x = s.getBytes(StandardCharsets.UTF_8);
            return u16(x.length).raw(x);
        }

        byte[] bytes() {
            return b.toByteArray();
        }
    }
}
