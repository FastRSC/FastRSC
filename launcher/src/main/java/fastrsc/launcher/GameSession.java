package fastrsc.launcher;

import fastrsc.server.login.CustomLogin;
import fastrsc.server.login.CustomPreLogin;
import fastrsc.server.login.LoginCodes;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.Usernames;
import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.Connection;
import fastrsc.server.net.Frame;
import fastrsc.server.net.FrameDecoder;
import fastrsc.server.net.FrameReader;
import fastrsc.server.net.PreLoginGate;
import fastrsc.server.protocol.ClientCommand;
import fastrsc.server.protocol.Families;
import fastrsc.server.protocol.Isaac;
import java.io.IOException;
import java.security.SecureRandom;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import openrsc.botlink.BotLink;
import openrsc.botlink.Channel;
import openrsc.botlink.LinkPool;

/**
 * A game client on a realm's port (docs/launcher-tunnel.md §4): what the world would answer before the login, the
 * login itself ended here, and then the client's frames carried on a channel of its world's link and back. The
 * connection is the shared transport's ({@code :net}): its frames come as it reads them, and what is written to it goes
 * out in order, a client that reads too slowly let go by its bound.
 *
 * <ol>
 *   <li>Before the login, the session id of the clients that wait for one (93 to 204), and the custom configs request,
 *       answered with the realm's configs carrying the launcher's RSA key: as the world's {@code PreLogin} does.
 *   <li>The login, decrypted with the launcher's key: its password must be the machine token, its character the
 *       user's; the world is the character's file's for the realm.
 *   <li>The channel's OPENED is the login's answer. After it every frame goes whole, the client's ISAAC kept here,
 *       but for {@code ::world}, which the launcher answers itself ({@link WorldCommand}).
 * </ol>
 */
final class GameSession {

    /**
     * The "Free channel memory" event's 2500 ms (World.java:895-916, DelayedEvent.java:16): how long after the world ends a
     * channel its client's connection is closed outright, what it has not taken dropped.
     */
    static final long FREE_CHANNEL_MS = 2500;
    /**
     * The most of the client's frames kept while its channel is between links, to go once it is reattached as a stalled
     * socket's would arrive late; past it they are dropped.
     */
    static final int BETWEEN_LINKS_MAX = 64 * 1024;
    private static final int LOGIN = 0;
    private static final int REGISTER_ACCOUNT = 2;
    private static final int FORGOT_PASSWORD = 4;
    private static final int RECOVERY_ATTEMPT = 8;
    private static final int RELOGIN = 19;
    private static final SecureRandom RANDOM = new SecureRandom();
    /** {@code ::world}'s answer when the character's file could not be written. */
    static final String NOT_SET = "Your world could not be set";
    /** Every session's close after the world ended the channel, on one thread. */
    private static final ScheduledThreadPoolExecutor TIMERS = timers();

    private static ScheduledThreadPoolExecutor timers() {
        ScheduledThreadPoolExecutor e = new ScheduledThreadPoolExecutor(1,
                r -> Thread.ofPlatform().name("client timers").daemon().unstarted(r));
        e.setRemoveOnCancelPolicy(true);
        return e;
    }

    /** What a session needs of the launcher. */
    interface Backend {
        boolean tokenMatches(String offered);

        Directory directory();

        Characters characters();

        RsaKeys rsa();

        /** The realm's configs frame, its RSA key the launcher's. */
        byte[] configs(String realm) throws IOException;

        /**
         * {@code r}'s channel on the link of the world JVM at {@code address}, connected if it is not: raw, the server's
         * bytes to {@code receiver} on the link's reader thread, and kept across a lost link (bot-link's managed
         * channel), which {@code listener} hears of.
         *
         * @throws BotLink.OpenRefused for an answer other than OK, its login code the client's
         */
        Carried open(String address, BotLink.OpenRequest r, Channel.Receiver receiver, LinkPool.Managed.Listener listener)
                throws IOException;

        void log(String line);

        /** A character's world written by its client's {@code ::world}: the window shows it now. */
        void worldSet();
    }

    /** A login's channel, as {@link Backend#open} opened it. */
    interface Carried {
        /** The login code its OPENED carried. */
        int code();

        /** The client's bytes, whole frames; dropped while the channel is between links. */
        void send(byte[] b, int off, int n);

        /** The client is gone: no reopen, and the channel closed as its leaving would close it. */
        void close();
    }

    /** The login as read: the version, the name, the custom login's uid and limits, an ISAAC family's keys. */
    record Login(int version, String username, String password, long uid, byte[] limits, int[] keys) {}

    private final Backend backend;
    private final String realm;
    private final Connection connection;
    private final long accepted;
    /** The world {@code POST /play} named for this connection's login (a number, or {@code default}); null for the file's. */
    private final String chosen;

    // Under this session's lock: the transport's reads, the timers, the opening and the link each come on a thread of
    // their own.
    private Login login;
    private boolean ended;
    /** The client's frames read after its login, before its channel is carried. */
    private final List<byte[]> afterLogin = new ArrayList<>();
    private Carried carried;
    /** Whether the channel has been opened, or its opening failed: frames are no longer kept for it. */
    private boolean opened;
    /** Whether the world ended the channel ({@link #release}). */
    private boolean released;
    /** Whether the login's answer is written: the world's frames before it wait in {@link #early}. */
    private boolean answered;
    private final List<byte[]> early = new ArrayList<>();
    /** What the client has read before its login, and the session id sent on the world's timer. */
    private PreLoginGate gate;
    private ScheduledFuture<?> freeChannel;
    /** Whether the channel is between links: the client's frames wait in {@link #betweenLinks} for the reattach. */
    private boolean between;
    private final List<byte[]> betweenLinks = new ArrayList<>();
    private int betweenBytes;

    /** {@code ::world} lines read, answered in order off the IO thread. */
    private final ArrayDeque<String> commands = new ArrayDeque<>();
    private boolean answering;
    /**
     * The world a GUI client sends at its next login, which its {@code ::world} updates as the answer writes the file
     * (docs/launcher-tunnel.md §8): the upgrade's, then each {@code ::world}'s; null for a plain login. The answering
     * thread's, handed on under this session's lock.
     */
    private String clientChoice;

    private volatile Directory.World world;
    private volatile ChannelFrames.Outbound outbound;

    /**
     * @param accepted when the connection was accepted ({@link System#nanoTime}), which the session id's timer counts from
     */
    GameSession(Backend backend, String realm, Connection connection, long accepted, String chosen) {
        this.backend = backend;
        this.realm = realm;
        this.connection = connection;
        this.accepted = accepted;
        this.chosen = chosen;
        this.clientChoice = chosen;
    }

    /**
     * The session id's timer started from the accept, as the world's own port starts it, its id drawn as upstream draws
     * it, {@code Functions.random(0, Integer.MAX_VALUE - 1)} (RSCSessionIdSender.java:28). A connection may wait for its
     * login as long as it likes, as on the world's own port, which upstream gives no time-out before the login
     * (Server.java:496-554).
     */
    synchronized void start() {
        gate = PreLoginGate.sendingSessionId(connection, accepted, PreLoginGate.SESSION_ID_MS, id -> {});
        gate.id(RANDOM.nextInt(Integer.MAX_VALUE));
    }

    /** A frame the client sent, as the transport read it. Its IO thread. */
    synchronized void read(Frame f) {
        if (ended) {
            return;
        }
        if (login == null) {
            gate.passes(f);
            frame(f.opcode(), f.payload(), f.length());
            return;
        }
        if (!released) {
            String line = ClientCommand.command(login.version(), f.opcode(), f.payload());
            if (line != null && WorldCommand.is(line)) {
                // Answered off the IO thread, since it writes a file and its messages go out between the world's frames.
                commands.add(line);
                if (!answering) {
                    answering = true;
                    Thread.ofVirtual().name("::world " + Usernames.sanitize(login.username())).start(this::answerCommands);
                }
                return;
            }
        }
        byte[] b = ChannelFrames.encode(f.opcode(), f.payload(), f.head());
        if (between) {
            if (betweenBytes + b.length <= BETWEEN_LINKS_MAX) {
                betweenLinks.add(b);
                betweenBytes += b.length;
            }
        } else if (carried != null) {
            carried.send(b, 0, b.length);
        } else if (!opened) {
            afterLogin.add(b);
        }
    }

    /**
     * Each {@code ::world} read, in order: the character's file written, and its answer sent to the client as the world's
     * game messages would be, between the world's frames (a channel's frames go on as they come).
     */
    private void answerCommands() {
        String name = Usernames.sanitize(login.username());
        while (true) {
            String line;
            synchronized (this) {
                line = commands.poll();
                if (line == null) {
                    answering = false;
                    return;
                }
            }
            List<String> messages;
            Directory d = backend.directory();
            String character = d.character(name);
            Directory.World on = world;
            if (character == null || on == null) {
                messages = List.of(NOT_SET);
            } else {
                try {
                    Characters files = backend.characters();
                    String next = clientChoice != null ? clientChoice : files.world(character, realm);
                    WorldCommand.Answer a = WorldCommand.answer(line, character, realm, on.world(), next, d, files);
                    messages = a.messages();
                    if (a.written() != null) {
                        clientChoice = clientChoice != null ? a.written() : null;
                        backend.worldSet();
                    }
                } catch (IOException | IllegalArgumentException e) {
                    backend.log(name + "'s world could not be written: " + e.getMessage());
                    messages = List.of(NOT_SET);
                }
            }
            ChannelFrames.Outbound o = outbound;
            if (o != null) {
                for (String m : messages) {
                    o.inject(ClientCommand.serverMessage(login.version(), m), this::toClient);
                }
            }
        }
    }

    /** {@code RSCConnectionHandler.read} for a frame read before the login (PreLogin.read). */
    private void frame(int opcode, byte[] payload, int length) {
        if (opcode == 19 && length < 2) {
            // ActionSender.sendInitialServerConfigs: the configs, then the connection closes (ActionSender.java:788-789).
            // The configs may need the realm's link, so they are fetched off the IO thread.
            ended = true;
            Thread.ofVirtual().name("configs " + realm).start(this::configs);
            return;
        }
        if (connection.client() == FrameDecoder.Client.CUSTOM) {
            switch (CustomPreLogin.answer(opcode, payload, length)) {
                case LOGIN -> custom(payload);
                case ZERO -> reply(0);
                case CLOSE -> close();
                case NONE, CONFIGS -> {}
            }
            return;
        }
        if (length <= 10 && opcode != 4) {
            return;
        }
        switch (opcode) {
            case LOGIN, RELOGIN -> authentic(payload, length);
            case FORGOT_PASSWORD -> authenticForgotPassword(payload);
            case RECOVERY_ATTEMPT -> authenticRecovery(payload);
            case REGISTER_ACCOUNT -> close();
            default -> {}
        }
    }

    /** One byte, then the close: how the world answers a recovery with password recovery off (D-no-recovery). */
    private void reply(int value) {
        connection.write(new byte[] {(byte) value});
        close();
    }

    /**
     * An authentic client's FORGOT_PASSWORD as the world answers it with recovery off: the name's hash, whose read past the
     * end closes the connection, then {@code 00 00} and the 0 with the close (LoginPacketHandler.java:749-800).
     */
    private void authenticForgotPassword(byte[] payload) {
        if (payload.length < 8) {
            close();
            return;
        }
        connection.write(new byte[] {0, 0});
        reply(0);
    }

    /**
     * An authentic client's RECOVERY_ATTEMPT as the world answers it with recovery off: the name's hash and random.dat's
     * int, six password blocks and five answers of length-prefixed blocks, a read past the end closing the connection
     * unanswered; then 0 written after the read and the unsuccessful 0 with the close (LoginPacketHandler.java:863-951).
     */
    private void authenticRecovery(byte[] b) {
        int at = 12;
        for (int i = 0; i < 6 && at >= 0; i++) {
            at = block(b, at);
        }
        for (int i = 0; i < 5 && at >= 0; i++) {
            if (at >= b.length) {
                at = -1;
                break;
            }
            int blocks = (int) Math.ceil((b[at++] & 0xFF) / 7.0);
            for (int j = 0; j < blocks && at >= 0; j++) {
                at = block(b, at);
            }
        }
        if (at < 0) {
            close();
            return;
        }
        connection.write(new byte[] {0});
        reply(0);
    }

    /** Past one length-prefixed block of {@code b} at {@code at}, or -1 when it runs past the end. */
    private static int block(byte[] b, int at) {
        if (at < 0 || at >= b.length) {
            return -1;
        }
        int end = at + 1 + (b[at] & 0xFF);
        return end <= b.length ? end : -1;
    }

    private void configs() {
        try {
            connection.write(backend.configs(realm));
        } catch (IOException | RuntimeException e) {
            backend.log("a client on " + realm + "'s port: " + e);
        }
        connection.closeAfterWrites();
    }

    /** The custom login (LoginPacketHandler.java:476-570). */
    private void custom(byte[] payload) {
        CustomLogin c;
        try {
            c = CustomLogin.parse(payload, backend.rsa()::decrypt);
        } catch (RuntimeException e) {
            backend.log("a client on " + realm + "'s port: " + e);
            close();
            return;
        }
        if (c == null) {
            close();
            return;
        }
        if (Families.framing(c.version()) != FrameReader.Framing.CUSTOM) {
            refuse(c.version(), LoginCodes.CLIENT_UPDATED);
            return;
        }
        accept(new Login(c.version(), c.username(), c.password(), c.uid(), c.limits(), null));
    }

    /**
     * An authentic login by its layout (LoginPacketHandler.java:103-466): past 204, 178 to 204, 93 to 177 (which is
     * answered {@code 00} first, and 100 for a block not of its session), below 93 ({@code 00 00} first).
     */
    private void authentic(byte[] payload, int length) {
        Login l;
        try {
            var modern = fastrsc.server.protocol.rev235.LoginBlock.parse(payload, length, backend.rsa()::decrypt);
            var legacy = modern != null ? null
                    : fastrsc.server.protocol.rev203.LoginBlock.parse(payload, length, backend.rsa()::decrypt);
            if (modern != null) {
                l = new Login(modern.version(), modern.username(), modern.password(), 0, new byte[0], modern.keys());
            } else if (legacy != null) {
                l = new Login(legacy.version(), legacy.username(), legacy.password(), 0, new byte[0], legacy.keys());
            } else {
                var blocks = fastrsc.server.protocol.rev177.LoginBlock.parse(payload, length, backend.rsa()::decrypt,
                        gate.sessionId());
                if (blocks != null) {
                    connection.write(new byte[] {0});
                    if (blocks.errored()) {
                        connection.write(new byte[] {(byte) LoginCodes.REGISTER_UNSUCCESSFUL});
                        close();
                        return;
                    }
                    l = new Login(blocks.version(), blocks.username(), blocks.password(), 0, new byte[0], null);
                } else {
                    var retro = fastrsc.server.protocol.rev69.LoginBlock.parse(payload, length);
                    if (retro == null) {
                        // A layout no branch takes, which upstream leaves unanswered (:403).
                        return;
                    }
                    connection.write(new byte[] {0, 0});
                    l = new Login(retro.version(), retro.username(), retro.password(), 0, new byte[0], null);
                }
            }
        } catch (RuntimeException e) {
            // The handler's read threw: the connection closes unanswered (RSCConnectionHandler.java:154-173).
            close();
            return;
        }
        FrameReader.Framing f = Families.framing(l.version());
        if (f == null || f == FrameReader.Framing.CUSTOM) {
            refuse(l.version(), LoginCodes.CLIENT_UPDATED);
            return;
        }
        accept(l);
    }

    private void refuse(int version, int response) {
        connection.write(new byte[] {(byte) LoginCodes.forVersion(version, response)});
        close();
    }

    /** Ended before the login: what was written goes out, then the connection closes. Nothing more is read. */
    private void close() {
        ended = true;
        gate.cancel();
        connection.closeAfterWrites();
    }

    /**
     * A login read whole: checked, then its world's channel opened off the IO thread, since it may wait on a link and
     * reads the character's file. Frames after it wait for the channel.
     */
    private void accept(Login l) {
        if (!backend.tokenMatches(l.password())) {
            refuse(l.version(), LoginCodes.INVALID_CREDENTIALS);
            return;
        }
        String name = backend.directory().character(Usernames.sanitize(l.username()));
        if (name == null) {
            refuse(l.version(), LoginCodes.INVALID_CREDENTIALS);
            return;
        }
        login = l;
        connection.named(Usernames.sanitize(l.username()));
        Thread.ofVirtual().name("login " + Usernames.sanitize(l.username())).start(this::carry);
    }

    /** The channel opened, its OPENED's code the login's answer, and the client's frames read meanwhile sent on it. */
    private void carry() {
        boolean in;
        try {
            in = open();
        } catch (IOException | RuntimeException e) {
            backend.log("a client on " + realm + "'s port: " + e);
            in = false;
        }
        if (!in) {
            synchronized (this) {
                opened = true;
                afterLogin.clear();
            }
        }
    }

    /**
     * The channel on the world the character's file names now, its OPENED's code written to the client as its login's
     * answer. A lost link is bot-link's to reopen on the same world: the server takes the held player up again and sends
     * the login's state afresh.
     */
    private boolean open() throws IOException {
        world = resolve();
        if (world == null) {
            refuseLoggedIn(LoginCodes.SERVER_REJECT);
            return false;
        }
        String name = Usernames.sanitize(login.username());
        FrameReader.Framing framing = Families.framing(login.version());
        outbound = new ChannelFrames.Outbound(framing, login.keys() == null ? null : new Isaac(login.keys()), backend.rsa().exponent(),
                backend.rsa().modulus());
        Carried c;
        try {
            c = backend.open(world.link(), new BotLink.OpenRequest(world.world(), login.version(), name, login.uid(),
                    login.limits()), (b, off, n) -> outbound.feed(b, off, n, this::toClient), channelListener());
        } catch (BotLink.OpenRefused e) {
            synchronized (this) {
                connection.write(new byte[] {(byte) e.code()});
                close();
            }
            return false;
        } catch (IOException e) {
            backend.log("world " + world.world() + " cannot be reached: " + e.getMessage());
            refuseLoggedIn(LoginCodes.SERVER_REJECT);
            return false;
        }
        synchronized (this) {
            if (ended) {
                c.close();
                return false;
            }
            install(framing);
        }
        if (chosen != null) {
            // The upgrade's choice kept once its login is in, so the window, a reconnect and a plain login agree.
            try {
                backend.characters().write(backend.directory().character(name), realm, chosen);
            } catch (IOException | IllegalArgumentException e) {
                backend.log(name + "'s world could not be written: " + e.getMessage());
            }
        }
        boolean gone;
        synchronized (this) {
            opened = true;
            connection.write(new byte[] {(byte) c.code()});
            answered = true;
            for (byte[] f : early) {
                connection.write(f);
            }
            early.clear();
            gone = ended;
            if (released) {
                closeReleased();
            } else if (!ended) {
                carried = c;
                for (byte[] f : afterLogin) {
                    c.send(f, 0, f.length);
                }
            }
            afterLogin.clear();
        }
        if (gone) {
            // The client went while the file was written: its channel closes as its leaving would close it.
            c.close();
            return false;
        }
        backend.log(name + " on world " + world.world());
        return true;
    }

    private synchronized void refuseLoggedIn(int response) {
        refuse(login.version(), response);
    }

    /** The character's world in the port's realm, by its file now: a number of the realm's, or default's. */
    private Directory.World resolve() throws IOException {
        Directory d = backend.directory();
        String name = d.character(Usernames.sanitize(login.username()));
        if (chosen != null) {
            return Characters.number(chosen) ? d.world(realm, Integer.parseInt(chosen)) : d.defaultWorld(realm);
        }
        String w = backend.characters().world(name, realm);
        Directory.World named = Characters.number(w) ? d.world(realm, Integer.parseInt(w)) : null;
        return named != null ? named : d.defaultWorld(realm);
    }

    private LinkPool.Managed.Listener channelListener() {
        return new LinkPool.Managed.Listener() {
            @Override
            public void lost() {
                // The frame the server had begun never ends; the reattached channel's bytes start a frame.
                outbound.discardPartial();
                synchronized (GameSession.this) {
                    between = true;
                }
            }

            @Override
            public void reattached(Channel c) {
                backend.log(Usernames.sanitize(login.username()) + " on world " + world.world() + " again");
                synchronized (GameSession.this) {
                    // What the client sent meanwhile goes now, late, as a stalled socket's bytes reach the world.
                    if (carried != null) {
                        for (byte[] f : betweenLinks) {
                            carried.send(f, 0, f.length);
                        }
                    }
                    betweenLinks.clear();
                    betweenBytes = 0;
                    between = false;
                }
            }

            @Override
            public void ended(Channel.End why, IOException error) {
                release();
            }
        };
    }

    /**
     * The family's framing from the login's answer on, as the world's own socket installs it when it answers the login,
     * the cipher made from the login's keys; frames read before then are the pre-login reader's.
     */
    private void install(FrameReader.Framing framing) {
        if (framing == FrameReader.Framing.ISAAC) {
            connection.authentic(new Isaac(login.keys()), Families.check(login.version()));
        } else if (framing != FrameReader.Framing.CUSTOM) {
            connection.plain(framing);
        }
    }

    /** A world's frame for the client, in order; held until the login's answer is written. Link reader. */
    private synchronized void toClient(byte[] f) {
        if (!answered) {
            early.add(f);
        } else {
            connection.write(f);
        }
    }

    /**
     * The world ended the channel: every frame it sent before goes to the client, then the connection closes, as the
     * world's own socket closes once the logout's confirm is written (ActionSender.java:1130-1146); a client too far behind
     * to have taken it all by {@link #FREE_CHANNEL_MS} is closed then, the rest dropped. What the client sends meanwhile is
     * dropped. Link reader.
     */
    private synchronized void release() {
        released = true;
        carried = null;
        betweenLinks.clear();
        between = false;
        if (answered) {
            closeReleased();
        }
    }

    private void closeReleased() {
        connection.closeAfterWrites();
        freeChannel = TIMERS.schedule(connection::close, FREE_CHANNEL_MS, TimeUnit.MILLISECONDS);
    }

    /** The session's timers still to run: the session id's, and the close after the world ended the channel. */
    synchronized int timersPending() {
        int n = gate != null && gate.pending() ? 1 : 0;
        if (freeChannel != null && !freeChannel.isDone()) {
            n++;
        }
        return n;
    }

    /** The client let go: its channel closed, as its leaving would close it, and its connection at once. */
    void end() {
        Carried c;
        synchronized (this) {
            ended = true;
            c = carried;
            carried = null;
            if (gate != null) {
                gate.cancel();
            }
        }
        if (c != null) {
            c.close();
        }
        if (!connection.closing()) {
            connection.close();
        }
    }
}
