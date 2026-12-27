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

        /** Channel {@code id}'s open held in {@code w}'s queue for a slot, its OPENED to come ({@link BotWire#HELD}). */
        void held(BotTransport.World w, int id);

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
        ENDED,
        /**
         * A hosted-family channel whose OPEN found its world full: its login's connection gone, the OPEN unanswered and its
         * id the link's, waiting in its world's queue for a slot (D-hosted-family).
         */
        HELD
    }

    /** What a hosted-family channel's OPEN asked for, which a held one logs in with again; {@code user} its link's. */
    record Asked(String username, String token, long uid, int interests, long user) {}

    /** The login's answer for a full world ({@code Logins.WORLD_IS_FULL}). */
    private static final int WORLD_IS_FULL = 14;

    private final BotTransport transport;
    final BotTransport.World world;
    private final int ordinal;
    /** The version OPEN named, whose family the channel carries. */
    final int version;
    /** Its player's family: the custom client's for a hosted-family channel. */
    private final fastrsc.server.protocol.ClientProfile.Family family;
    /** Whether it is a hosted-family channel ({@link HostedFamily}): a deliberate deviation (design §2, D-hosted-family). */
    final boolean hosted;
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

    /** A hosted-family channel's messages coming in, under this. */
    private final HostedFamily.Reader messages;
    /** What the world wrote a hosted-family channel since its last SEAT, under this. */
    private final EngineFrames.Out records;
    /** What its bot cares about, as OPEN and INTEREST set it, and what its records were last written for. */
    private volatile int interests;
    private int applied;
    private int closingFor;
    private final int[] self = new int[4];

    private volatile boolean joined;
    private volatile boolean closing;
    private volatile boolean closed;
    private volatile String player;
    /** A hosted-family channel's OPEN, which a full world holds and opens again; under this. */
    private Asked asked;
    /** The number it waits as in its world's queue, from the first time its OPEN found the world full; 0 for none. */
    long waiter;

    BotChannel(BotTransport.World world, int ordinal, Carrier link, int id, String name, byte[] tokenHash, int version) {
        this(world, ordinal, link, id, name, tokenHash, version, 0);
    }

    /** A channel of {@code version}, a hosted-family one caring about {@code interests}. */
    BotChannel(BotTransport.World world, int ordinal, Carrier link, int id, String name, byte[] tokenHash, int version, int interests) {
        this.transport = world.transport();
        this.world = world;
        this.ordinal = ordinal;
        this.version = version;
        this.hosted = version == HostedFamily.VERSION;
        this.family = hosted ? fastrsc.server.protocol.ClientProfile.Family.CUSTOM : fastrsc.server.protocol.ClientProfile.Family.of(version);
        this.messages = hosted ? new HostedFamily.Reader() : null;
        this.records = hosted ? new EngineFrames.Out() : null;
        this.interests = interests;
        this.applied = interests;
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

    /** A hosted-family channel's OPEN, kept to log it in again should its world be full. */
    synchronized void asked(Asked asked) {
        this.asked = asked;
    }

    /** Whether it waits for a slot, its OPEN held. */
    boolean held() {
        return state == State.HELD;
    }

    /** What carries it while it is held; null once it is not. */
    synchronized Carrier heldBy() {
        return state == State.HELD ? link : null;
    }

    /**
     * A held OPEN's slot come: a new channel for its id, a new connection of its world with the next ordinal, the carrier's
     * in its place, its OPEN in flight again; this one ended. Null for one no longer held. Game thread.
     */
    synchronized BotChannel reopened() {
        if (state != State.HELD || link == null || asked == null) {
            return null;
        }
        Carrier carrier = link;
        BotChannel c = new BotChannel(world, world.ordinals.getAsInt(), carrier, id, name, tokenHash, version, asked.interests());
        c.asked(asked);
        c.waiter = waiter;
        waiter = 0;
        link = null;
        end();
        carrier.openSent();
        carrier.put(id, c);
        return c;
    }

    /** The OPEN it was opened by. */
    synchronized Asked opening() {
        return asked;
    }

    /**
     * A held OPEN answered at last with {@code status} and the login's {@code code}, its id the carrier's no more: in the
     * link's own frames, as its world may be going. Any thread.
     */
    synchronized void letGo(int status, int code) {
        if (state != State.HELD) {
            return;
        }
        if (link != null) {
            link.forget(id, this);
            link.opened(null, id, status, BotTransport.code(version, code), 0);
        }
        link = null;
        unwait();
        end();
    }

    /** Waits for a slot no more, if it did. */
    private void unwait() {
        long n = waiter;
        waiter = 0;
        world.unhold(n);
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
    synchronized boolean received(Carrier from, int channel, byte[] b) throws BotWire.ProtocolException {
        if (link != from || id != channel) {
            // Taken over by a reattach or closed by the server since the reader looked it up: bytes crossing its CLOSED.
            return true;
        }
        if (state != State.OPEN) {
            return false;
        }
        if (hosted) {
            messages.feed(b, this::message);
        } else {
            feed(b, b.length);
        }
        return true;
    }

    /**
     * One of a hosted-family channel's messages from its engine: a command, read once its player is in the world as a
     * hosted seat's is, or its interests; any other type, the trusted extension's among them, the link's protocol error
     * (docs/self-hosted-bots.md §3.4). A deliberate deviation (design §2, D-hosted-family).
     */
    private void message(int type, byte[] body) throws BotWire.ProtocolException {
        switch (type) {
            case HostedFamily.COMMAND -> {
                if (body.length == 0) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a hosted COMMAND with no command");
                }
                if (!joined || closing) {
                    return;
                }
                byte[] fields = java.util.Arrays.copyOfRange(body, 1, body.length);
                handled.addAndGet(body.length);
                world.sink.accept(new NetEvent.Read(this, new Frame(body[0] & 0xFF, fields, body.length, true, fields.length, null, false,
                        true)));
            }
            case HostedFamily.INTEREST -> {
                if (body.length != 2) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a hosted INTEREST of " + body.length + " bytes");
                }
                interests = ((body[0] & 0xFF) << 8) | (body[1] & 0xFF);
            }
            default -> throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a hosted message of type " + type + " on a launcher link");
        }
    }

    /**
     * A hosted-family channel's tick, at its world's flush point on the game thread: its interests, changed since, applied
     * to its records from the next tick on; then its SEAT, while its player is in the world or records wait.
     */
    synchronized void tickEnd(BotTransport.Hooks hooks) {
        if (state != State.OPEN) {
            return;
        }
        boolean in = hooks.self(this, self);
        if (in && interests != applied) {
            hooks.interests(this, interests);
            applied = interests;
        }
        if (in || records.size() > 0) {
            seat(hooks.tick(), in);
        }
    }

    /** A hosted-family channel's RULES, first after its OPENED OK. Under the channel. */
    private void rules(Carrier l, int id) {
        if (hosted) {
            byte[] m = HostedFamily.rules(Math.max(0, world.hooks.idleMs()));
            l.data(this, id, m, 0, m.length);
        }
    }

    private void seat(int tick, boolean in) {
        byte[] m = HostedFamily.seat(tick, in ? EngineFrames.IN_WORLD | self[3] : 0, in ? self[0] : 0, in ? self[1] : 0, in ? self[2] : 0,
                records.toByteArray(), records.size());
        records.reset();
        link.data(this, id, m, 0, m.length);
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
     * up, when its player has joined and is not leaving, the token is the one it opened with and the family its own, a
     * hosted-family channel's by a hosted-family OPEN alone, which gives its {@code interests}: the
     * old link, if still open, told it was taken over; the world asked to send the login state, after which OPENED
     * answers. False, and nothing done, otherwise. Link reader of {@code to}.
     */
    boolean tryReattach(Carrier to, int toId, byte[] hash, fastrsc.server.protocol.ClientProfile.Family family, boolean hostedFamily,
            int interests) {
        synchronized (this) {
            if (!joined || closing || !(state == State.OPEN || state == State.DETACHED) || family != this.family
                    || hostedFamily != hosted || !java.security.MessageDigest.isEqual(hash, tokenHash)) {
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
            if (hosted) {
                messages.reset();
                records.reset();
                this.interests = interests;
            }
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
            rules(to, toId);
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
                unwait();
                end();
            }
            case HELD -> {
                unwait();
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
            if (hosted) {
                records.bytes(b, off, len);
            } else {
                link.data(this, id, b, off, len);
            }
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
        if (hosted && code == WORLD_IS_FULL && !map) {
            // Held, not refused: its OPEN waits in its world's queue for a slot, its id the link's, and is answered once
            // it is let in. A deliberate deviation (design §2, D-hosted-family).
            transport.refund(host);
            state = State.HELD;
            world.hold(this, asked != null ? asked.user() : 0);
            l.held(world, id);
            return;
        }
        unwait();
        if (version > 204 ? (code & 0x40) != 0 : code == 0 || code == 1) {
            successCode = code;
            state = State.OPEN;
            l.opened(world, id, BotWire.OK, code, 0);
            rules(l, id);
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
        if (state == State.HELD) {
            // The world closes the connection its full answer went to: the world told, the OPEN held on.
            transport.ended(this);
            if (!told) {
                told = true;
                world.sink.accept(new NetEvent.Closed(this));
                closed = true;
            }
            return;
        }
        closing = true;
        switch (state) {
            case LOGIN -> {
                // Closed with its login unanswered, as the world closes a connection whose login it will not read: the
                // client retries.
                unwait();
                link.openAnswered();
                link.forget(id, this);
                link.opened(world, id, BotWire.THROTTLED, BotTransport.code(version, 7), 1000);
            }
            case OPEN -> {
                if (hosted) {
                    // What the world wrote last, its logout's, then why it closed, as a seat's TICK carries them.
                    if (records.size() > 0) {
                        seat(world.hooks.tick(), false);
                    }
                    byte[] m = HostedFamily.control(EngineFrames.CLOSED, closingFor != 0 ? closingFor : world.hooks.closedCode(this));
                    link.data(this, id, m, 0, m.length);
                }
                link.closeChannel(id, this, BotWire.BY_SERVER);
            }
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

    /** A deliberate deviation (design §2, D-hosted-family). */
    @Override
    public boolean hosted() {
        return hosted;
    }

    @Override
    public int interests() {
        return hosted ? interests : 0xFF;
    }

    @Override
    public synchronized void closingFor(int code) {
        closingFor = code;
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
