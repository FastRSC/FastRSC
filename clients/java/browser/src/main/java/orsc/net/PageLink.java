package orsc.net;

import fastrsc.server.login.CustomLogin;
import fastrsc.server.login.CustomPreLogin;
import fastrsc.server.login.LoginCodes;
import fastrsc.server.login.Usernames;
import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.Families;
import java.io.ByteArrayOutputStream;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.LongSupplier;
import openrsc.botlink.Wire;

/**
 * The browser client's link to its world's JVM: one WebSocket of fastrsc's bot transport (docs/bot-transport.md) for the
 * page, signed in once, in HELLO, by the browser token the website minted for its character, with no zstd: the browser's
 * own permessage-deflate compresses it (§12.9). Each
 * socket the client opens is answered here before its login as the world answers it, the configs from WELCOME's, as
 * the launcher's port answers (docs/launcher-tunnel.md §4); its login opens a channel, whose OPENED code is the login's
 * answer, and its frames go whole on it from then on. The login's password is not read: the link is signed in already.
 *
 * <p>A lost link is opened again and the channel reattached, reattach only, while the world holds the player, the
 * client's frames meanwhile kept, as a stalled socket's arrive late; a channel that cannot be reattached ends as its
 * socket would. The client sees none of it (docs/launcher-tunnel.md §13).
 *
 * <p>Single-threaded: every call comes on the page's one thread, the WebSocket's events and the timer's ticks included.
 * Nothing here blocks; {@link BrowserLink} gives the client its blocking streams.
 */
public final class PageLink {

    /** The WebSocket under the link: the browser's, or a test's. */
    public interface WebSocket {
        void send(byte[] b);

        void close();
    }

    /**
     * Opens a WebSocket to {@code url} with the transport's subprotocol, whose events come back as {@link #up},
     * {@link #received} and {@link #down}, each naming it.
     */
    public interface Connector {
        WebSocket connect(String url);
    }

    /** HELLO's client name, for the world's logs. */
    static final String CLIENT = "fastrsc-browser";
    /** A probe PING goes this long after the last; a link with no PONG in {@link #ROUND_TRIP_MS} is lost (bot-link's). */
    static final long PROBE_MS = 5_000;
    static final long ROUND_TRIP_MS = 15_000;
    /** The most a connect waits for WELCOME. */
    static final long CONNECT_MS = 15_000;
    /** The most of a socket's frames kept while its channel is between links, as the launcher keeps them. */
    static final int BETWEEN_LINKS_MAX = 64 * 1024;
    /** The most of a channel's bytes one DATA frame takes: every message within the server's WebSocket frame limit. */
    static final int DATA_MAX = Wire.MAX_WS_MESSAGE - 16;

    private static final int OK = 0;
    private static final int REFUSED = 1;
    private static final int THROTTLED = 4;

    private final String url;
    private final int world;
    private final Connector connector;
    private final LongSupplier clock;
    private String token;
    /** A token the page gave while a channel was open, taken up once none is. */
    private String nextToken;

    private WebSocket ws;
    private Wire.Reader reader;
    private boolean welcomed;
    private long connectedAt;
    /** The realm's configs frame from the last WELCOME; null before any. */
    private byte[] configs;
    private long holdS = 30;
    /** An ERROR that refuses every link (unsupported protocol, the token rejected): none is opened again on this token. */
    private int refusedBy = -1;
    /** The last link's failure, for a socket waiting to connect. */
    private String failure;
    private long probeAt;
    private long pingAt;
    private long nonce;

    /** While a channel is between links: when the next connect may go, the backoff after it, and when to give up. */
    private long reopenAt;
    private long backoff = 250;
    private long reopenDeadline;

    private int nextChannel = 1;
    private final List<Socket> sockets = new ArrayList<>();
    private final Map<Integer, Socket> byChannel = new HashMap<>();

    public PageLink(String url, String token, int world, Connector connector, LongSupplier clock) {
        this.url = url;
        this.token = token;
        this.world = world;
        this.connector = connector;
        this.clock = clock;
    }

    /**
     * A new socket of the client's. It may be used once {@link Socket#connecting} is false; {@link Socket#refused} says
     * whether the link could not be had.
     */
    public Socket socket() {
        Socket s = new Socket();
        if (welcomed || refusedBy == Wire.ERROR_SESSION_REJECTED && configs != null) {
            s.connecting = false;
            s.rejected = !welcomed;
        } else if (refusedBy >= 0) {
            s.connecting = false;
            s.refused = true;
            return s;
        } else if (ws == null) {
            connect();
        }
        sockets.add(s);
        return s;
    }

    /**
     * The page's token after a logout, minted again: a link opened later signs in with it. A link up with none of its
     * channels in use is let go now; else once none is.
     */
    public void token(String t) {
        if (t == null || t.isEmpty() || t.equals(token)) {
            return;
        }
        if (inUse()) {
            nextToken = t;
            return;
        }
        takeToken(t);
    }

    private void takeToken(String t) {
        token = t;
        nextToken = null;
        refusedBy = -1;
        if (ws != null) {
            WebSocket was = ws;
            reset();
            was.close();
        }
    }

    /** The page is going: each channel closed as its client's leaving closes it, then the link. */
    public void leave() {
        for (Socket s : new ArrayList<>(sockets)) {
            s.close();
        }
        if (ws != null) {
            WebSocket was = ws;
            reset();
            was.close();
        }
    }

    private boolean inUse() {
        for (Socket s : sockets) {
            if (s.state == State.OPENING || s.state == State.CARRIED || s.state == State.BETWEEN) {
                return true;
            }
        }
        return false;
    }

    private void connect() {
        reader = new Wire.Reader(Wire.MAX_FRAME);
        welcomed = false;
        connectedAt = clock.getAsLong();
        ws = connector.connect(url);
    }

    private void reset() {
        ws = null;
        reader = null;
        welcomed = false;
        pingAt = 0;
        byChannel.clear();
    }

    /** {@code w} is open: the preamble and HELLO, the token in it, no compression offered. */
    public void up(WebSocket w) {
        if (w != ws) {
            return;
        }
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        byte[] pre = Wire.preamble();
        b.write(pre, 0, pre.length);
        byte[] hello = new Wire.Out().str(CLIENT).str(token).uv(0).u8(0).control(Wire.HELLO);
        b.write(hello, 0, hello.length);
        w.send(b.toByteArray());
    }

    /** Bytes from the server on {@code w}. */
    public void received(WebSocket w, byte[] b) {
        if (w != ws) {
            return;
        }
        try {
            reader.feed(b, 0, b.length, this::frame);
        } catch (java.io.IOException e) {
            // A malformed frame; an ERROR has ended the link already.
            if (w == ws) {
                lost(e.getMessage(), -1);
                w.close();
            }
        }
    }

    /** {@code w} closed or failed. */
    public void down(WebSocket w) {
        if (w == ws) {
            lost("the link closed", -1);
        }
    }

    /** The timer: the probe, the connect's limit and the reopens. */
    public void tick() {
        long now = clock.getAsLong();
        if (ws != null && !welcomed && now - connectedAt > CONNECT_MS) {
            WebSocket was = ws;
            lost("no WELCOME in " + CONNECT_MS / 1000 + " s", -1);
            was.close();
        } else if (welcomed && pingAt != 0 && now - pingAt > ROUND_TRIP_MS) {
            WebSocket was = ws;
            lost("no PONG in " + ROUND_TRIP_MS / 1000 + " s", -1);
            was.close();
        } else if (welcomed && pingAt == 0 && now - probeAt >= PROBE_MS) {
            probeAt = now;
            pingAt = now;
            ws.send(new Wire.Out().uv(++nonce).control(Wire.PING));
        }
        if (ws == null && reopenAt != 0 && now >= reopenAt) {
            reopenAt = 0;
            if (now >= reopenDeadline) {
                endBetween();
            } else {
                connect();
            }
        }
        for (Socket s : new ArrayList<>(sockets)) {
            if (s.state == State.BETWEEN && s.retryAt != 0 && now >= s.retryAt && welcomed) {
                s.retryAt = 0;
                if (now >= reopenDeadline) {
                    s.end();
                } else {
                    open(s, true);
                }
            }
        }
    }

    private void frame(Wire.Reader.Frame f) throws java.io.IOException {
        if (f.data()) {
            Socket s = byChannel.get(f.channel());
            if (s != null) {
                s.fromWorld(f.payload());
            }
            return;
        }
        Wire.In in = new Wire.In(f.payload());
        switch (f.type()) {
            case Wire.WELCOME -> welcome(in);
            case Wire.OPENED -> {
                int channel = in.uvInt();
                int status = in.u8();
                int code = in.u8();
                long retryAfterMs = in.uv();
                Socket s = byChannel.get(channel);
                if (s != null) {
                    s.opened(status, code, retryAfterMs);
                }
            }
            case Wire.CLOSED -> {
                Socket s = byChannel.remove(in.uvInt());
                if (s != null) {
                    s.closedByWorld();
                }
            }
            case Wire.PING -> ws.send(new Wire.Out().uv(in.uv()).control(Wire.PONG));
            case Wire.PONG -> pingAt = 0;
            case Wire.ERROR -> {
                int code = in.uvInt();
                WebSocket was = ws;
                lost("the world refused the link (" + code + "): " + in.str(), code);
                was.close();
                throw new java.io.IOException("ended");
            }
            default -> {}
        }
    }

    private void welcome(Wire.In in) throws java.io.IOException {
        in.uvInt();
        in.uvInt();
        in.str();
        int worlds = in.uvInt();
        for (int i = 0; i < worlds; i++) {
            in.uvInt();
        }
        in.uvInt();
        in.uvInt();
        in.uvInt();
        in.uvInt();
        holdS = Math.max(1, in.uvInt());
        configs = in.bytes();
        welcomed = true;
        failure = null;
        probeAt = clock.getAsLong();
        backoff = 250;
        for (Socket s : new ArrayList<>(sockets)) {
            if (s.connecting) {
                s.connecting = false;
            } else if (s.state == State.BETWEEN) {
                open(s, true);
            }
        }
    }

    /**
     * The link gone: a socket not yet logged in ends with it, as its own connection would; an open under way is answered
     * as the launcher answers a lost open (SERVER_REJECT); a carried channel waits between links for a reopen, unless
     * {@code error} refuses every link.
     */
    private void lost(String why, int error) {
        reset();
        failure = why;
        boolean refusing = error == Wire.ERROR_SESSION_REJECTED || error == Wire.ERROR_UNSUPPORTED;
        if (refusing) {
            refusedBy = error;
        }
        long now = clock.getAsLong();
        boolean between = false;
        for (Socket s : new ArrayList<>(sockets)) {
            if (s.connecting) {
                s.connecting = false;
                s.refused = true;
                sockets.remove(s);
            } else if (s.state == State.CARRIED || s.state == State.BETWEEN) {
                if (refusing) {
                    s.end();
                } else {
                    s.between(now);
                    between = true;
                }
            } else if (s.state == State.OPENING) {
                s.answer(LoginCodes.SERVER_REJECT);
            } else {
                s.end();
            }
        }
        if (between) {
            if (reopenDeadline == 0) {
                reopenDeadline = now + holdS * 4 * 1000;
            }
            reopenAt = now + backoff;
            backoff = Math.min(4_000, backoff * 2);
        } else {
            reopenDeadline = 0;
            takeNextToken();
        }
    }

    private boolean anyBetween() {
        for (Socket s : sockets) {
            if (s.state == State.BETWEEN) {
                return true;
            }
        }
        return false;
    }

    private void endBetween() {
        for (Socket s : new ArrayList<>(sockets)) {
            if (s.state == State.BETWEEN) {
                s.end();
            }
        }
        reopenDeadline = 0;
        takeNextToken();
    }

    private void takeNextToken() {
        if (nextToken != null && !inUse()) {
            takeToken(nextToken);
        }
    }

    /** OPEN for {@code s}'s login, on the link up now: reattach only for a channel between links. */
    private void open(Socket s, boolean reattachOnly) {
        int channel = nextChannel++;
        s.channel = channel;
        byChannel.put(channel, s);
        CustomLogin l = s.login;
        ws.send(new Wire.Out().uv(channel).uv(world).uv(l.version()).str(Usernames.sanitize(l.username())).i64(l.uid())
                .bytes(l.limits()).uv(reattachOnly ? Wire.REATTACH_ONLY : 0).control(Wire.OPEN));
    }

    private void data(int channel, byte[] b, int off, int n) {
        for (int at = 0; at < n; at += DATA_MAX) {
            ws.send(Wire.frame(Wire.dataHead(channel), b, off + at, Math.min(DATA_MAX, n - at)));
        }
    }

    enum State {
        /** Before the login: the world's answers are this link's. */
        PRE,
        /** The login read, its channel's OPENED awaited. */
        OPENING,
        CARRIED,
        /** The channel's link lost: its reattach awaited. */
        BETWEEN,
        ENDED
    }

    /** One socket of the client's: its bytes as its streams read and write them. */
    public final class Socket {
        private State state = State.PRE;
        boolean connecting = true;
        boolean refused;
        /**
         * Whether the link's token is refused: a login is answered INVALID_CREDENTIALS, the world's answer to a wrong
         * password.
         */
        boolean rejected;
        private final FrameReader frames = new FrameReader();
        private final ChannelFrames.Outbound out = new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null);
        private CustomLogin login;
        private int channel = -1;
        private boolean closeWhenOpened;
        private long retryAt;
        /** The client's frames after its login, before its channel is carried, or while it is between links. */
        private final ByteArrayOutputStream held = new ByteArrayOutputStream();
        private final ArrayDeque<byte[]> toClient = new ArrayDeque<>();
        private int headAt;
        private int available;
        private boolean eof;

        private Socket() {
            frames.markCustom();
        }

        /** Whether it waits for the link's WELCOME. */
        public boolean connecting() {
            return connecting;
        }

        /** Whether the link could not be had: the socket's connect fails. */
        public boolean refused() {
            return refused;
        }

        /** Why the link could not be had. */
        public String failure() {
            return failure != null ? failure : "the link could not be opened";
        }

        /** Bytes the client may read now. */
        public int available() {
            return available;
        }

        /** Up to {@code n} bytes into {@code b}: how many, 0 while none has come, -1 once the socket has ended. */
        public int read(byte[] b, int off, int n) {
            if (available == 0) {
                return eof ? -1 : 0;
            }
            int got = 0;
            while (got < n && !toClient.isEmpty()) {
                byte[] head = toClient.peekFirst();
                int take = Math.min(n - got, head.length - headAt);
                System.arraycopy(head, headAt, b, off + got, take);
                got += take;
                headAt += take;
                if (headAt == head.length) {
                    toClient.removeFirst();
                    headAt = 0;
                }
            }
            available -= got;
            return got;
        }

        /** The client's bytes. */
        public void write(byte[] b, int off, int n) {
            if (state == State.ENDED || n <= 0) {
                return;
            }
            byte[] in = off == 0 ? b : java.util.Arrays.copyOfRange(b, off, off + n);
            ByteArrayOutputStream after = new ByteArrayOutputStream();
            frames.feed(in, n, (opcode, payload, length, wireBytes, head) -> {
                if (state == State.PRE) {
                    preLogin(opcode, payload, length);
                } else if (state != State.ENDED) {
                    byte[] f = ChannelFrames.encode(opcode, payload, head);
                    after.write(f, 0, f.length);
                }
            });
            if (after.size() == 0) {
                return;
            }
            if (state == State.CARRIED) {
                byte[] a = after.toByteArray();
                data(channel, a, 0, a.length);
            } else if (state == State.OPENING || state == State.BETWEEN && held.size() + after.size() <= BETWEEN_LINKS_MAX) {
                byte[] a = after.toByteArray();
                held.write(a, 0, a.length);
            }
        }

        /** The client closed it: its channel closed as its leaving closes a socket's. */
        public void close() {
            if (state == State.CARRIED && ws != null) {
                byChannel.remove(channel);
                ws.send(new Wire.Out().uv(channel).control(Wire.CLOSE));
            } else if (state == State.OPENING && channel >= 0) {
                closeWhenOpened = true;
                return;
            }
            gone();
        }

        private void gone() {
            state = State.ENDED;
            eof = true;
            sockets.remove(this);
            takeNextToken();
        }

        /** {@code RSCConnectionHandler.read} before the login, as the world answers it for a custom client. */
        private void preLogin(int opcode, byte[] payload, int length) {
            switch (CustomPreLogin.answer(opcode, payload, length)) {
                case CONFIGS -> {
                    deliver(configs);
                    end();
                }
                case ZERO -> {
                    deliver(new byte[] {0});
                    end();
                }
                case CLOSE -> end();
                case LOGIN -> login(payload);
                case NONE -> {}
            }
        }

        /** The custom login (LoginPacketHandler.java:476-570), its password block left unread. */
        private void login(byte[] payload) {
            CustomLogin c = CustomLogin.parse(payload, block -> block);
            if (c == null) {
                end();
                return;
            }
            if (Families.framing(c.version()) != FrameReader.Framing.CUSTOM) {
                answer(LoginCodes.forVersion(c.version(), LoginCodes.CLIENT_UPDATED));
                return;
            }
            if (rejected || !welcomed) {
                answer(rejected ? LoginCodes.INVALID_CREDENTIALS : LoginCodes.SERVER_REJECT);
                return;
            }
            login = c;
            state = State.OPENING;
            open(this, false);
        }

        /** The login's answer, then the close. */
        private void answer(int code) {
            deliver(new byte[] {(byte) code});
            end();
        }

        private void opened(int status, int code, long retryAfterMs) {
            if (state == State.BETWEEN) {
                if (status == OK) {
                    state = State.CARRIED;
                    if (!anyBetween()) {
                        reopenDeadline = 0;
                    }
                    flushHeld();
                    return;
                }
                byChannel.remove(channel);
                // Already logged in while the old player departs, or throttled: the reattach may go shortly (bot-link's).
                if (status == REFUSED && code == 4 || status == THROTTLED) {
                    retryAt = clock.getAsLong() + Math.max(250, retryAfterMs);
                } else {
                    end();
                }
                return;
            }
            if (state != State.OPENING) {
                return;
            }
            deliver(new byte[] {(byte) code});
            if (status != OK) {
                byChannel.remove(channel);
                end();
                return;
            }
            state = State.CARRIED;
            if (closeWhenOpened) {
                close();
                return;
            }
            flushHeld();
        }

        private void flushHeld() {
            if (held.size() > 0) {
                byte[] h = held.toByteArray();
                held.reset();
                data(channel, h, 0, h.length);
            }
        }

        private void fromWorld(byte[] b) {
            if (state == State.CARRIED) {
                out.feed(b, 0, b.length, this::deliver);
            }
        }

        /** The world ended the channel: what it sent goes to the client, then the socket closes. */
        private void closedByWorld() {
            if (state == State.OPENING) {
                answer(LoginCodes.SERVER_REJECT);
            } else {
                end();
            }
        }

        private void between(long now) {
            if (state == State.CARRIED) {
                // The frame the world had begun never ends; the reattached channel's bytes start a frame.
                out.discardPartial();
                held.reset();
            }
            state = State.BETWEEN;
            retryAt = 0;
        }

        private void deliver(byte[] b) {
            if (b != null && b.length > 0 && !eof) {
                toClient.addLast(b);
                available += b.length;
            }
        }

        /** Ended from this side: what was delivered is read, then the end. */
        private void end() {
            if (state == State.CARRIED && ws != null && byChannel.remove(channel) != null) {
                ws.send(new Wire.Out().uv(channel).control(Wire.CLOSE));
            }
            if (channel >= 0) {
                byChannel.remove(channel);
            }
            gone();
        }
    }
}
