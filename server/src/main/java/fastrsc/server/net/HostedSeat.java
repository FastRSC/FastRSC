package fastrsc.server.net;

/**
 * A hosted bot's connection (docs/hosted-engine.md §4): a seat its engine opened on a world, logged in through the world's
 * own login with its hosted token in the password's place, as a bot channel is ({@link #botChannel}), and so held to no
 * per-IP count. What the world writes to it, the login's answer first, goes to its engine in the world's next
 * {@link EngineFrames#TICK}: the answer as a control, the rest as the seat's records. Its engine's commands come in as its
 * own packets, flagged {@link Frame#hosted}, each a {@link NetEvent.Read} as a socket's packet is. A seat whose link is
 * lost stays as a silent connection, its player held to the activity time-out. It holds its bot's memory as its engine
 * sent it, for its player's saves to write ({@link fastrsc.server.persist.HostedMemory.Source}).
 * A deliberate deviation (design §2, D-hosted-engine).
 */
final class HostedSeat implements Connection, fastrsc.server.persist.HostedMemory.Source {

    enum State {
        LOGIN,
        OPEN,
        /** Let go of by its link with its player in the world, held for a reattach. */
        DETACHED,
        /** Taken up again by an OPEN on a link, the world's answer awaited. */
        REATTACHING,
        ENDED
    }

    private final EngineWorld world;
    private final int ordinal;
    private final String host;
    /**
     * The relabel replay's seat that logs in with its recorded socket's own login packet ({@link EngineWorld#pin}): a
     * socket to the world until its player joins, so its admission and login are the socket's. Only a host with the test
     * capability makes one.
     */
    final boolean socketLogin;
    private final long created = System.nanoTime();
    /** Its engine's number for it, on its link. Guarded by the world. */
    int id;
    /** The character's name as the login sanitizes it, lower case, and its token's digest: what a reattach is held to. */
    String name;
    byte[] token;
    /** Its login's answer, a success, which a reattach's OPENED repeats. Guarded by the world. */
    int answer;
    /** The CLOSED code its close is for, where the seat knows it; 0 for the player's own logout's. */
    volatile int closingFor;
    /** The link it was opened on, null once lost. Guarded by the world. */
    EngineLink link;
    /** Guarded by the world. */
    State state = State.LOGIN;
    /** What the world wrote since the last tick's frame took it. Guarded by the world. */
    final EngineFrames.Out records = new EngineFrames.Out();
    /** The NPCs' indices last sent as hidden from its player. */
    int[] hidden = new int[0];
    /** Its engine checks its views. Set under the world's lock. */
    volatile boolean checkViews;
    /** What its bot cares about ({@link Connection#interests}), as OPEN and INTEREST set it. */
    volatile int interests = 0xFF;
    /** The interests its player's records were last written for, by the world's {@code Hooks.interests}. */
    int applied = 0xFF;
    /** Taken out of the link's seats once the tick's frame has carried what it was written last. Guarded by the world. */
    boolean gone;
    /** The world has been told it closed. Set under the world's lock. */
    volatile boolean told;

    /** Where its bot's memory as kept is ({@link EngineWorld#tickEnd}). Guarded by the world. */
    enum Memory {
        /** Not read yet: once its player is in the world. */
        WANTED,
        ASKED,
        /** Held here: sent to its engine at its login's answer and at each reattach. */
        HELD
    }

    /** Guarded by the world. */
    Memory memory = Memory.WANTED;
    /** The tick its memory is read again from, after a read that failed. Guarded by the world. */
    int memoryAgainAt;
    /** Its character's user, once its memory is held. Guarded by the world. */
    long userId;
    /** The hub's mark of its read in flight ({@link HostedUsers#asking}), 0 for none. Guarded by the world. */
    long reading;
    /** Its user's memory no longer held for it ({@link HostedUsers#unseated}). Guarded by the world. */
    boolean unseated;
    /** Its {@code bot.memory} as its engine sent it. Guarded by the world. */
    final EngineWorld.Held bot = new EngineWorld.Held();
    /** Each store's part coming in chunks, by store and part ({@link EngineWorld#memory}). Guarded by the world. */
    final java.io.ByteArrayOutputStream[] parts = new java.io.ByteArrayOutputStream[6];
    /** Its memory's MEMORY records to go to its engine, a link's share each tick. Guarded by the world. */
    final java.util.ArrayDeque<byte[]> memoryOut = new java.util.ArrayDeque<>();

    private volatile boolean joined;
    private volatile boolean closing;
    private volatile long handled;
    private volatile long written;
    private volatile String player;

    HostedSeat(EngineWorld world, EngineLink link, int id, int ordinal, String host) {
        this(world, link, id, ordinal, host, false);
    }

    HostedSeat(EngineWorld world, EngineLink link, int id, int ordinal, String host, boolean socketLogin) {
        this.world = world;
        this.link = link;
        this.id = id;
        this.ordinal = ordinal;
        this.host = host;
        this.socketLogin = socketLogin;
    }

    /** Taken up as seat {@code seat} of {@code l}, its bot caring about {@code interests}. Under the world's lock. */
    void reattaching(EngineLink l, int seat, int interests) {
        link = l;
        id = seat;
        state = State.REATTACHING;
        this.interests = interests;
        applied = -1;
        hidden = new int[0];
        checkViews = false;
        records.reset();
    }

    /** Its engine's command of {@code kind}, its fields {@code body}, for the player once it is in the world. */
    void command(int kind, byte[] body) {
        if (!joined || closing) {
            return;
        }
        handled += body.length + 1;
        world.sink.accept(new NetEvent.Read(this, new Frame(kind, body, body.length + 1, true, body.length, null, false, true)));
    }

    /**
     * A recorded custom client's packet, {@code opcode} and {@code payload}, as the seat's own (the relabel replay): read
     * when it is handled ({@link Frame#relabel}); false, dropping it, once the seat closes, and before the player joins
     * unless the seat logs in as its socket did. Its wire size is the custom client's frame's.
     */
    boolean relabelled(int opcode, byte[] payload) {
        if (closing || !joined && !socketLogin) {
            return false;
        }
        handled += payload.length + 3;
        // Before its player joins, a seat that logs in as its socket did reads its packets as the socket's client's.
        world.sink.accept(new NetEvent.Read(this, new Frame(opcode, payload, payload.length + 3, joined, payload.length, null, false, joined,
                joined)));
        return true;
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

    @Override
    public long acceptedNanos() {
        return created;
    }

    @Override
    public long bytesHandled() {
        return handled;
    }

    @Override
    public boolean closed() {
        return told;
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

    private void write(byte[] b, int off, int len) {
        if (len <= 0) {
            return;
        }
        written += len;
        world.written(this, b, off, len);
    }

    @Override
    public long bytesWritten() {
        return written;
    }

    @Override
    public boolean closing() {
        return closing;
    }

    @Override
    public void close() {
        closing = true;
        if (world.closed(this)) {
            world.sink.accept(new NetEvent.Closed(this));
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
        throw new UnsupportedOperationException("a hosted seat carries typed commands, no ISAAC");
    }

    @Override
    public void plain(FrameReader.Framing framing) {
        throw new UnsupportedOperationException("a hosted seat carries typed commands, no client's framing");
    }

    @Override
    public FrameDecoder.Client client() {
        return FrameDecoder.Client.CUSTOM;
    }

    @Override
    public boolean botChannel() {
        return !socketLogin;
    }

    @Override
    public boolean hosted() {
        return true;
    }

    @Override
    public boolean trusted() {
        return true;
    }

    @Override
    public void closingFor(int code) {
        closingFor = code;
    }

    @Override
    public boolean viewsChecked() {
        return checkViews;
    }

    @Override
    public int interests() {
        return interests;
    }

    @Override
    public Wire.Handshake handshake() {
        return new Wire.Handshake(false, "fastrsc-hosted", null, null);
    }

    @Override
    public fastrsc.server.persist.HostedMemory.Saved take(int kind) {
        return world.take(this, kind);
    }

    @Override
    public void stored(fastrsc.server.persist.HostedMemory.Saved s) {
        world.stored(s);
    }

    @Override
    public String toString() {
        return "hosted seat " + ordinal + " (" + (player != null ? player : "seat " + id) + ")";
    }
}
