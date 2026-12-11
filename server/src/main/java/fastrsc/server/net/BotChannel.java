package fastrsc.server.net;

import java.util.concurrent.atomic.AtomicLong;

/**
 * One channel of a bot transport link (docs/bot-transport.md §2, §12.2): a {@link Connection} of its own to its world,
 * with its own ordinal, frame decoder, session and player, which never sees the link. Its family's stream runs inside it,
 * as on a socket after the login's answer but with no ISAAC: the login itself is the transport's OPEN, handed to the world
 * as the custom login packet its plain mode sends whatever the family, and the answer byte the world writes back is turned
 * into OPENED.
 *
 * <p>The channel outlives its link: a lost link leaves a joined channel's player in the world as a connection cut where
 * the world sees nothing leaves it, writes to it dropped, until the world's own rules take it out, the 30 s with no packet
 * (GameStateUpdater.java:116-118) or a logout, and meanwhile an OPEN of the same account and family with the same session
 * token on any link of the JVM reattaches the channel there (§3.10). A deliberate deviation (design §2, D-bot-reattach).
 * A CLOSE is its client's leaving, as a socket its client closes: the world told at once, with no hold.
 *
 * <p>What carries it is a {@link Carrier}: a bot link ({@link BotLink}), or a session the map started ({@link MapStarted}),
 * held by the map links that control it, a deliberate deviation (design §2, D-map-control).
 */
final class BotChannel implements Connection {

    /**
     * What a channel needs of what carries it to its client: the opens in flight, its id in the carrier's table, the
     * answer to its open, its bytes and its end. Each call may come from any thread; none blocks.
     */
    interface Carrier {
        /** An open handed to a world, its answer not yet come. */
        void openSent();

        /** An open answered. */
        void openAnswered();

        /** {@code c} is the carrier's channel {@code id} from now on. */
        void put(int id, BotChannel c);

        /** Channel {@code id} free again, if it still names {@code c}. */
        void forget(int id, BotChannel c);

        /** The server ends channel {@code id}, if it still names {@code c}, for {@code reason} ({@link BotWire#CLOSED}'s). */
        void closeChannel(int id, BotChannel c, int reason);

        /** Channel {@code id}'s open answered: OPENED's status, the family's code, and how long to wait before another. */
        void opened(BotTransport.World w, int id, int status, int code, int retryAfterMs);

        /** {@code c}'s bytes, written by its world, for channel {@code id}. Under {@code c}. */
        void data(BotChannel c, int id, byte[] b, int off, int len);

        /** The carrier as the log names it. */
        String label();

        /** The client's address, as {@link ClientAddresses} names it. */
        String host();

        /** Whether the carrier came over TLS, or from a trusted proxy that ended it. */
        boolean tls();

        /** The client's name, as its HELLO gave it. */
        String client();

        /** Whether it is the browser client's link ({@link BotLink#browser}): a deliberate deviation (design §2, D-browser-link). */
        default boolean browser() {
            return false;
        }

        /** Whether it is a map link's: a deliberate deviation (design §2, D-map-control). */
        default boolean map() {
            return false;
        }

        /** What its WebSocket upgrade said of the client, a browser link's or a map link's; null otherwise. */
        default Wire.Handshake upgrade() {
            return null;
        }

        /** An open of its was refused NOT_YOURS: whatever signed the carrier in checked again. */
        default void notYours() {}
    }

    enum State {
        /** The login handed to the world, its answer not yet written. */
        LOGIN,
        /** Answered OK: the world's bytes go out as DATA. */
        OPEN,
        /** Its link lost, its player in the world until the world closes it: writes dropped. */
        DETACHED,
        /** Taken up by an OPEN on a link, the world asked to send the full login state: writes dropped until it has. */
        REATTACHING,
        /** Ended: the world told. */
        ENDED
    }

    private final BotTransport transport;
    final BotTransport.World world;
    private final int ordinal;
    /** The version OPEN named, whose family the channel carries. */
    final int version;
    private final fastrsc.server.protocol.ClientProfile.Family family;
    final String host;
    final boolean tls;
    final String client;
    /** The account's name as the login sanitizes it, lower case: what a reattach is looked up by. */
    final String name;
    /** Whether its link is a browser link ({@link BotLink#browser}), as a reattach, by the same token, keeps it. */
    private final boolean browser;
    /** Whether the map started it ({@link MapStarted}). */
    private final boolean map;
    /** Its opening link's WebSocket upgrade, a browser channel's or a map control's; else null. */
    private final Wire.Handshake upgrade;
    private final byte[] tokenHash;
    private final FrameDecoder decoder = new FrameDecoder();
    private final AtomicLong handled = new AtomicLong();
    private final AtomicLong written = new AtomicLong();
    private final long created = System.nanoTime();

    /** Written under this; {@code id} and {@code state} read by the link's reader without it, so volatile. */
    Carrier link;
    volatile int id;
    volatile State state = State.LOGIN;
    private int successCode;
    private boolean told;
    /**
     * What waits for the link {@code queuedOn} to write of this channel, in its batch {@code queuedBatch}: the DATA bytes,
     * the 4 MiB a socket may queue (U7) counted against them. Under that link's lock.
     */
    BotLink queuedOn;
    long queuedBatch;
    long queuedBytes;
    /** Whether the transport's count of the host's channels still holds this one. */
    final java.util.concurrent.atomic.AtomicBoolean counted = new java.util.concurrent.atomic.AtomicBoolean(true);

    private volatile boolean joined;
    private volatile boolean closing;
    private volatile boolean closed;
    private volatile String player;

    BotChannel(BotTransport.World world, int ordinal, Carrier link, int id, String name, byte[] tokenHash, int version) {
        this.transport = world.transport();
        this.world = world;
        this.ordinal = ordinal;
        this.version = version;
        this.family = fastrsc.server.protocol.ClientProfile.Family.of(version);
        this.link = link;
        this.id = id;
        this.host = link.host();
        this.tls = link.tls();
        this.client = link.client();
        this.name = name;
        this.tokenHash = tokenHash;
        this.browser = link.browser();
        this.map = link.map();
        this.upgrade = link.browser() || link.map() ? link.upgrade() : null;
        decoder.markCustom();
    }

    /**
     * The world told of the channel, then its login packet read, the custom client's; then the family's framing, so a
     * frame the client sends once it has OPENED is read as its family's whenever the join comes.
     */
    void start(byte[] loginFrame) {
        world.sink.accept(new NetEvent.Accepted(this));
        feed(loginFrame, loginFrame.length);
        if (family != fastrsc.server.protocol.ClientProfile.Family.CUSTOM) {
            decoder.plain(FrameReader.Framing.valueOf(fastrsc.server.protocol.Codecs.channelFraming(family).name()));
        }
    }

    /**
     * A DATA frame's bytes on {@code from}'s channel {@code channel}, the next of the channel's stream; false, and nothing
     * done, when the channel is still that one and not open. Link reader of {@code from}.
     */
    synchronized boolean received(Carrier from, int channel, byte[] b) {
        if (link != from || id != channel) {
            // Taken over by a reattach or closed by the server since the reader looked it up: bytes crossing its CLOSED.
            return true;
        }
        if (state != State.OPEN) {
            return false;
        }
        feed(b, b.length);
        return true;
    }

    private void feed(byte[] b, int n) {
        decoder.feed(b, n, joined, f -> {
            world.sink.accept(new NetEvent.Read(this, f));
            handled.addAndGet(f.wireBytes());
        });
        if (decoder.broken()) {
            // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
            close();
        }
    }

    /**
     * An OPEN of {@code family} with the session token {@code hash} as {@code to}'s channel {@code toId} takes the channel
     * up, when its player has joined and is not leaving, the token is the one it opened with and the family its own: the
     * old link, if still open, told it was taken over; the world asked to send the login state, after which OPENED
     * answers. False, and nothing done, otherwise. Link reader of {@code to}.
     */
    boolean tryReattach(Carrier to, int toId, byte[] hash, fastrsc.server.protocol.ClientProfile.Family family) {
        synchronized (this) {
            if (!joined || closing || !(state == State.OPEN || state == State.DETACHED) || family != this.family
                    || !java.security.MessageDigest.isEqual(hash, tokenHash)) {
                return false;
            }
            to.openSent();
            to.put(toId, this);
            if (state == State.OPEN && link != null) {
                link.closeChannel(id, this, BotWire.TAKEN_OVER);
                transport.log.accept(link.label() + " channel " + id + " (" + player + ") taken over by " + to.label());
            }
            state = State.REATTACHING;
            link = to;
            id = toId;
            decoder.discardPartial();
        }
        world.hooks.reattach(this, ok -> reattached(to, toId, ok));
        return true;
    }

    /** The world's answer to a reattach, which always comes, and alone lets the open in flight go. Game thread. */
    private synchronized void reattached(Carrier to, int toId, boolean ok) {
        to.openAnswered();
        if (state != State.REATTACHING || link != to || id != toId) {
            return;
        }
        if (ok) {
            state = State.OPEN;
            to.opened(world, toId, BotWire.OK, successCode, 0);
            transport.log.accept(to.label() + " channel " + toId + " reattached " + player);
        } else {
            // The player is leaving or gone: the open is refused as already logged in, which the client retries, and the
            // channel ends as a lost connection.
            to.forget(toId, this);
            to.opened(world, toId, BotWire.REFUSED, BotTransport.code(version, 4), 0);
            end();
        }
    }

    /**
     * The link the channel is on was lost, or with {@code leaving} the client closed the channel: a closed channel is a
     * closed socket, its player asked to leave (RSCConnectionHandler.java:137-151); a lost link's joined player is told
     * nothing, as a world whose client's connection was cut silently hears nothing, and leaves by the world's rules, the
     * activity time-out (GameStateUpdater.java:116-118) or a logout, whose close ends the channel. Link reader.
     */
    synchronized void detach(Carrier from, boolean leaving) {
        if (link != from) {
            return;
        }
        link = null;
        switch (state) {
            case LOGIN -> {
                from.openAnswered();
                end();
            }
            case OPEN -> {
                if (joined && !closing && !leaving) {
                    state = State.DETACHED;
                } else {
                    end();
                }
            }
            case REATTACHING -> end();
            default -> {}
        }
    }

    /**
     * A session the map started, held since its last control ended, taken up again by {@code to} as a control attaches:
     * open on it once more, with nothing sent, as what the world writes to it is dropped. False for one not held so.
     * A deliberate deviation (design §2, D-map-control).
     */
    synchronized boolean resume(Carrier to) {
        if (state != State.DETACHED || !joined || closing || link != null) {
            return false;
        }
        link = to;
        state = State.OPEN;
        return true;
    }

    /** Ended: the world told its read side ended, once, and the transport's counts let go. */
    private void end() {
        state = State.ENDED;
        transport.ended(this);
        if (!told) {
            told = true;
            world.sink.accept(new NetEvent.Closed(this));
            closed = true;
        }
    }

    @Override
    public int ordinal() {
        return ordinal;
    }

    @Override
    public int clientPort() {
        return 0;
    }

    @Override
    public String hostAddress() {
        return host;
    }

    /** When its OPEN made it: it has no socket of its own, and is sent no session id. */
    @Override
    public long acceptedNanos() {
        return created;
    }

    @Override
    public long bytesHandled() {
        return handled.get();
    }

    @Override
    public boolean closed() {
        return closed;
    }

    @Override
    public void write(byte[] bytes) {
        write(bytes, 0, bytes.length);
    }

    @Override
    public void write(byte[] buf, int length, java.util.function.Consumer<byte[]> sent) {
        write(buf, 0, length);
        sent.accept(buf);
    }

    private synchronized void write(byte[] b, int off, int len) {
        if (len <= 0) {
            return;
        }
        written.addAndGet(len);
        if (state == State.LOGIN) {
            answered(b[off] & 0xFF);
            off++;
            len--;
        }
        if (state == State.OPEN && len > 0) {
            link.data(this, id, b, off, len);
        }
    }

    /**
     * The login's answer byte, its family's code: from 205 a code with 0x40 joins (LoginPacketHandler.java:198-205,
     * :545-548), up to 204 a 0 or 1 does (LoginRequest.java:293-296, translateNewToOld's success and reconnect); any other
     * is a refusal, after which the world closes the connection.
     */
    private void answered(int code) {
        Carrier l = link;
        l.openAnswered();
        if (version > 204 ? (code & 0x40) != 0 : code == 0 || code == 1) {
            successCode = code;
            state = State.OPEN;
            l.opened(world, id, BotWire.OK, code, 0);
            return;
        }
        // 3, 5 and 7 are each family's own for a wrong password, a client to update and too many logins, but below 93,
        // where 7 is 100 (RegisterLoginResponse.java:81-119).
        int status = switch (code) {
            case 3 -> BotWire.NOT_YOURS;
            case 7 -> BotWire.THROTTLED;
            case 5 -> BotWire.NOT_TAKEN;
            default -> BotWire.REFUSED;
        };
        l.forget(id, this);
        l.opened(world, id, status, code, status == BotWire.THROTTLED ? 1000 : 0);
        if (status != BotWire.THROTTLED && !map) {
            transport.refund(host);
        }
        if (status == BotWire.NOT_YOURS) {
            l.notYours();
        }
        state = State.DETACHED;
        link = null;
    }

    @Override
    public long bytesWritten() {
        return written.get();
    }

    @Override
    public boolean closing() {
        return closing;
    }

    @Override
    public synchronized void close() {
        closing = true;
        switch (state) {
            case LOGIN -> {
                // Closed with its login unanswered, as the world closes a connection whose login it will not read: the
                // client retries.
                link.openAnswered();
                link.forget(id, this);
                link.opened(world, id, BotWire.THROTTLED, BotTransport.code(version, 7), 1000);
            }
            case OPEN -> link.closeChannel(id, this, BotWire.BY_SERVER);
            case REATTACHING -> {
                link.forget(id, this);
                link.opened(world, id, BotWire.REFUSED, BotTransport.code(version, 4), 0);
            }
            default -> {}
        }
        if (state != State.ENDED) {
            link = null;
            end();
        }
    }

    @Override
    public void closeAfterWrites() {
        close();
    }

    @Override
    public void joined(boolean joined) {
        this.joined = joined;
    }

    @Override
    public void named(String player) {
        this.player = player;
    }

    @Override
    public void authentic(fastrsc.server.protocol.Isaac in, FrameReader.OpcodeCheck check) {
        throw new UnsupportedOperationException("a bot channel carries no ISAAC: its family's frames go in the clear");
    }

    @Override
    public void plain(FrameReader.Framing framing) {
        decoder.plain(framing);
    }

    @Override
    public FrameDecoder.Client client() {
        return decoder.client();
    }

    @Override
    public boolean botChannel() {
        return true;
    }

    @Override
    public boolean browserChannel() {
        return browser;
    }

    /** A deliberate deviation (design §2, D-map-control). */
    @Override
    public boolean mapChannel() {
        return map;
    }

    /**
     * A browser channel's is its link's WebSocket upgrade's, the browser's own, as its game WebSocket's would be; a bot
     * channel's names the link's client. A deliberate deviation (design §2, D-browser-link).
     */
    @Override
    public Wire.Handshake handshake() {
        return upgrade != null ? new Wire.Handshake(upgrade.tls(), upgrade.userAgent(), upgrade.origin(), upgrade.forwardedFor())
                : new Wire.Handshake(tls, "fastrsc-bot " + client, null, null);
    }

    @Override
    public String toString() {
        return (map ? "map control " : "bot channel ") + ordinal + " (" + name + ")";
    }
}
