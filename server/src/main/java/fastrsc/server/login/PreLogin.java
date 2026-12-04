package fastrsc.server.login;

import fastrsc.server.model.GameWorld;
import fastrsc.server.net.Connection;
import fastrsc.server.net.Frame;
import fastrsc.server.net.NetEvent;
import fastrsc.server.protocol.Out;
import fastrsc.server.rng.Purpose;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Consumer;

/**
 * What a connection does before it has a player, on the game thread between ticks, as the reference
 * does it in lockstep (reference LockstepPreLogin.java, LockstepSessionIds.java): connections in
 * accept-ordinal order, each admitted first (the session id), then its packets in arrival order.
 * Each packet takes the path upstream gives it when it is read (RSCConnectionHandler.java:65-122): one
 * read before the player joined is a pre-login packet, whatever has happened since.
 *
 * <p>An idle pass runs whenever the game thread has something here to do; in lockstep only the pass right before a
 * tick hands logins over, so the login executor sees them in ordinal order. Live every pass hands them over, as
 * upstream's IO thread does as it reads them (RSCConnectionHandler.java:105-106).
 */
public final class PreLogin {

    /** {@code OpcodeIn.FORGOT_PASSWORD} before a login (ReverseOpcodeLookup.java:16). */
    private static final int FORGOT_PASSWORD = 4;
    /** In a session's waiting frames, where its timer decided its session id ({@link NetEvent.SessionIdDecided}). */
    private static final Frame SESSION_ID_DECIDED = new Frame(-1, new byte[0], 0, false);

    private final GameWorld world;
    private final int sessionIdTimer;
    /** The connections open, and those closed with something of theirs still to handle. */
    private final Map<Connection, Session> sessions = new HashMap<>();
    /** By ordinal: connections not admitted yet, or with packets waiting. */
    private final TreeMap<Integer, Session> due = new TreeMap<>();
    private final List<Session> timerPending = new ArrayList<>();
    private final byte[] configFrame;
    private final Consumer<Session> loginHandler;
    private final Consumer<Session> closeHandler;
    private final PlayerPackets playerPackets;
    private final fastrsc.server.net.PacketFilter filter;
    private final boolean idleLogins;
    private final SessionIdTimers sessionIdTimers;
    private boolean pending;

    /** Where a packet read while the connection had a player goes. */
    public interface PlayerPackets {
        void queue(Session s, Frame f);
    }

    /**
     * Where a session id drawn at a connection's admission goes, for the connection's own timer to send
     * ({@link fastrsc.server.net.PreLoginGate}).
     */
    public interface SessionIdTimers {
        void drawn(Connection c, int id);
    }

    /**
     * @param idleLogins whether an idle pass hands logins over too (live)
     * @param sessionIdTimers where the session ids go for each connection's timer to send, off the game thread and on the
     *     wall clock as upstream's thread sends them (live); null for the game thread to send each at a tick start, as the
     *     reference does in lockstep
     */
    public PreLogin(GameWorld world, byte[] configFrame, Consumer<Session> loginHandler, Consumer<Session> closeHandler,
            PlayerPackets playerPackets, fastrsc.server.net.PacketFilter filter, boolean idleLogins,
            SessionIdTimers sessionIdTimers) {
        this.world = world;
        this.filter = filter;
        this.idleLogins = idleLogins;
        this.sessionIdTimers = sessionIdTimers;
        this.sessionIdTimer = world.config.game().sessionIdSenderTimer();
        this.configFrame = configFrame;
        this.loginHandler = loginHandler;
        this.closeHandler = closeHandler;
        this.playerPackets = playerPackets;
    }

    public void on(NetEvent e) {
        switch (e) {
            case NetEvent.Accepted a -> {
                Session s = new Session(a.connection());
                sessions.put(a.connection(), s);
                due.put(s.ordinal(), s);
                pending = true;
            }
            case NetEvent.Read r -> {
                Session s = sessions.get(r.connection());
                if (s == null) {
                    return;
                }
                // One read with a player waits too while the connection has packets waiting, so none overtakes another.
                if (!r.frame().joined() || due.containsKey(s.ordinal())) {
                    s.waiting.add(r.frame());
                    due.put(s.ordinal(), s);
                    pending = true;
                } else {
                    playerPackets.queue(s, r.frame());
                }
            }
            case NetEvent.SessionIdDecided d -> {
                Session s = sessions.get(d.connection());
                if (s != null) {
                    // In order with the frames waiting before it: a login read before the timer ran has none yet.
                    s.waiting.add(SESSION_ID_DECIDED);
                    due.put(s.ordinal(), s);
                    pending = true;
                }
            }
            case NetEvent.Closed c -> {
                Session s = sessions.get(c.connection());
                if (s != null) {
                    s.closed = true;
                    // channelUnregistered (RSCConnectionHandler.java:137-151): the host's connection count goes down first;
                    // one not yet admitted is counted at its admission, and goes down there.
                    if (s.admitted && !s.connection.botChannel()) {
                        filter.removeConnection(s.connection, s.connection.hostAddress());
                    }
                    closeHandler.accept(s);
                    if (!due.containsKey(s.ordinal())) {
                        sessions.remove(s.connection);
                    }
                }
            }
        }
    }

    /** An idle pass has something to do: a connection to admit, or a packet it handles. */
    public boolean pending() {
        return pending;
    }

    public Session session(Connection c) {
        return sessions.get(c);
    }

    /** The sessions held, for a test. */
    public int sessionsHeld() {
        return sessions.size();
    }

    /**
     * Admits every waiting connection and handles its packets, in ordinal order. Without
     * {@code logins}, a connection's packets from its first login on wait for a pass that takes them.
     */
    public void run(boolean logins) {
        logins |= idleLogins;
        if (due.isEmpty() || !logins && !pending) {
            return;
        }
        for (Session s : new ArrayList<>(due.values())) {
            if (!s.admitted && s.connection.botChannel()) {
                // A bot channel is not a connection to the packet filter (its link is the transport's) and has no session
                // id: its login is the transport's, a deliberate deviation (design §2, D-bot-transport).
                s.admitted = true;
                s.canSendSessionId = false;
            } else if (!s.admitted) {
                s.admitted = true;
                // channelRegistered (RSCConnectionHandler.java:125-133): a connection the filter refuses is closed, its host
                // banned for network_flood_ip_ban_minutes, and never sent a session id.
                if (!filter.admit(s.connection, s.connection.hostAddress())) {
                    s.refused = true;
                    s.connection.close();
                } else {
                    admitted(s);
                }
                // Closed before its admission: Netty registers every channel before it unregisters it, so the count its
                // admission took goes down again (RSCConnectionHandler.java:125-151).
                if (s.closed) {
                    filter.removeConnection(s.connection, s.connection.hostAddress());
                }
            }
            if (s.refused) {
                s.waiting.clear();
            }
            while (!s.waiting.isEmpty()) {
                Frame f = s.waiting.peek();
                if (!logins && logsIn(s, f)) {
                    break;
                }
                s.waiting.poll();
                try {
                    read(s, f);
                } catch (RuntimeException e) {
                    // channelRead runs on the connection's IO thread, where what it throws reaches exceptionCaught, which
                    // closes that channel alone (RSCConnectionHandler.java:154-173); here it would end the game thread.
                    if (e instanceof UnsupportedOperationException u) {
                        world.notBuilt.contain(u, "connection " + s.ordinal(), "its packet " + f.opcode());
                    }
                    world.log("Exception caught in RSCConnectionHandler Network I/O: " + e);
                    s.waiting.clear();
                    s.connection.close();
                    break;
                }
            }
        }
        for (Iterator<Session> it = due.values().iterator(); it.hasNext(); ) {
            Session s = it.next();
            if (s.admitted && s.waiting.isEmpty()) {
                it.remove();
                if (s.closed) {
                    // Its packets read before its close and handled after it: their times go too (U9).
                    filter.forget(s.connection);
                    sessions.remove(s.connection);
                }
            }
        }
        pending = false;
        for (Session s : due.values()) {
            if (!s.admitted || !s.waiting.isEmpty() && (idleLogins || !logsIn(s, s.waiting.peek()))) {
                pending = true;
            }
        }
    }

    /** Whether a packet on a connection with no player goes to the login handler (RSCConnectionHandler.java:96, :105-106). */
    static boolean logsIn(Session s, Frame f) {
        return !(f.opcode() == 19 && f.length() < 2) && reachesLoginHandler(s, f);
    }

    /**
     * RSCConnectionHandler.java:105: a packet of more than 10 bytes, or a forgotten password of more than 8, the authentic
     * client's username hash with its frame's opcode byte. A custom client's forgotten password is its username to a
     * newline, which the gate lets through only from 8 characters on, so upstream never answers a shorter one; fastrsc
     * lets it through at any length, a deliberate deviation (design §2, U64).
     */
    private static boolean reachesLoginHandler(Session s, Frame f) {
        return f.length() > 10 || f.opcode() == FORGOT_PASSWORD
                && (f.length() > 8 || s.connection.client() == fastrsc.server.net.FrameDecoder.Client.CUSTOM);
    }

    /**
     * The session id: at admission with no timer; else drawn now for the connection's timer to send; else, in lockstep, at
     * the first tick start the timer has run out by.
     */
    private void admitted(Session s) {
        if (sessionIdTimer <= 0) {
            decideSessionId(s);
        } else if (sessionIdTimers != null) {
            s.drawnSessionId = drawSessionId(s);
            sessionIdTimers.drawn(s.connection, s.drawnSessionId);
        } else {
            s.admittedAt = world.gameTime();
            timerPending.add(s);
        }
    }

    /** A tick starts: the session ids whose timer has run out, in accept order. */
    public void tickStart() {
        if (timerPending.isEmpty()) {
            return;
        }
        long now = world.gameTime();
        List<Session> ready = new ArrayList<>();
        for (Iterator<Session> it = timerPending.iterator(); it.hasNext(); ) {
            Session s = it.next();
            if (now - s.admittedAt >= sessionIdTimer) {
                it.remove();
                ready.add(s);
            }
        }
        ready.sort((a, b) -> Integer.compare(a.ordinal(), b.ordinal()));
        for (Session s : ready) {
            if (!s.closed) {
                decideSessionId(s);
            }
        }
    }

    /**
     * Draw 0 of ({@code session-id}, ordinal), a stream not kept (ordinals are never reused),
     * {@code nextInt(Integer.MAX_VALUE)}: upstream's
     * {@code Functions.random(0, Integer.MAX_VALUE - 1)} (RSCSessionIdSender.java:28). Eight bytes, the id as a long, once
     * a session request was read; else four when nothing has been read yet, none otherwise (RSCSessionIdSender.java:30-44).
     */
    private void decideSessionId(Session s) {
        int id = drawSessionId(s);
        s.sessionId = id;
        byte[] b = {(byte) (id >> 24), (byte) (id >> 16), (byte) (id >> 8), (byte) id};
        if (s.longSessionId) {
            s.connection.write(new byte[] {0, 0, 0, 0, b[0], b[1], b[2], b[3]});
        } else if (s.canSendSessionId) {
            s.connection.write(b);
        }
    }

    private int drawSessionId(Session s) {
        return world.streams.once(Purpose.SESSION_ID, s.ordinal()).nextInt(Integer.MAX_VALUE);
    }

    /** {@code RSCConnectionHandler.read} for a packet read before the player joined. */
    private void read(Session s, Frame f) {
        if (f == SESSION_ID_DECIDED) {
            s.sessionId = s.drawnSessionId;
            return;
        }
        s.canSendSessionId = false;
        if (f.joined()) {
            playerPackets.queue(s, f);
            return;
        }
        // The session request of a 196 to 204 client, its byte a part of the username's hash that 233 sends only by chance
        // (RSCConnectionHandler.java:76-93). Too short for the login gate, it goes no further.
        if (f.length() == 2 && f.opcode() == 32 && f.payload().length > 0 && f.payload()[0] >= 0 && f.payload()[0] <= 31) {
            s.longSessionId = true;
        }
        if (f.opcode() == 19 && f.length() < 2) {
            if (!filter.shouldAllowPacket(s.connection, s.connection.hostAddress(), false)) {
                world.log("Packet 19 with size " + f.length() + " not allowed for null player with IP " + s.connection.hostAddress()
                        + ", closing channel");
                s.connection.close();
                return;
            }
            // ActionSender.sendInitialServerConfigs: the configs, then the connection closes (ActionSender.java:788-789).
            s.connection.write(configFrame);
            s.connection.close();
        } else if (reachesLoginHandler(s, f)) {
            loginHandler.accept(withFrame(s, f));
        }
    }

    private Session withFrame(Session s, Frame f) {
        s.loginFrame = f;
        return s;
    }

    /** An outbound frame for a connection, between ticks. */
    public static void send(Session s, Out o) {
        s.connection.write(o.frame());
    }
}
