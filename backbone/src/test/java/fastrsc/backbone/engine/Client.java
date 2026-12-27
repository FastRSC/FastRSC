package fastrsc.backbone.engine;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.ChatCipher;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Predicate;

/**
 * A scripted custom client on a real socket: the session id, the login (LoginPacketHandler.java:476-535, the password
 * in an RSA block), then the server's frames as they come, each a u16 length counting itself and the opcode
 * (RSCProtocolEncoderMain.java:33-39), the opcode, the payload.
 */
final class Client implements AutoCloseable {

    static final int CUSTOM_CLIENT = 10010;
    static final int ACCOUNT_LOGGEDIN = 4;
    /** Inbound: the heartbeat, the logout request, a private message, a friend's add. */
    static final int HEARTBEAT = 67;
    static final int LOGOUT = 102;
    static final int PRIVATE_MESSAGE = 218;
    static final int ADD_FRIEND = 195;
    static final int REMOVE_FRIEND = 167;
    /** Outbound: a friend's update, a private message sent and received, the logout's confirm (SEND_LOGOUT_REQUEST_CONFIRM). */
    static final int FRIEND_UPDATE = 149;
    static final int MESSAGE_SENT = 87;
    static final int MESSAGE_RECEIVED = 120;
    static final int LOGGED_OUT = 4;

    /** A frame from the server; {@code null} payload marks the connection's end. */
    record Frame(int opcode, byte[] payload) {
        static final Frame END = new Frame(-1, null);

        /** The payload's strings in order, each ended by a newline, as the custom client reads them. */
        List<String> strings() {
            List<String> out = new ArrayList<>();
            int from = 0;
            for (int i = 0; i < payload.length; i++) {
                if (payload[i] == 10) {
                    out.add(new String(payload, from, i - from, StandardCharsets.UTF_8));
                    from = i + 1;
                }
            }
            return out;
        }
    }

    /** A friend update as the custom client reads it (PayloadCustomGenerator.java:529-536). */
    record FriendUpdate(String name, String formerName, int status, String worldName) {
        static FriendUpdate of(Frame f) {
            byte[] b = f.payload();
            int at = 0;
            int end = indexOf(b, at);
            String name = new String(b, at, end - at, StandardCharsets.UTF_8);
            at = end + 1;
            end = indexOf(b, at);
            String former = new String(b, at, end - at, StandardCharsets.UTF_8);
            at = end + 1;
            int status = b[at++] & 0xff;
            String world = at < b.length ? new String(b, at, indexOf(b, at) - at, StandardCharsets.UTF_8) : "";
            return new FriendUpdate(name, former, status, world);
        }

        private static int indexOf(byte[] b, int from) {
            for (int i = from; i < b.length; i++) {
                if (b[i] == 10) {
                    return i;
                }
            }
            return b.length;
        }
    }

    /** An NPC in view: its server index, its definition's id, its tile. */
    record Npc(int index, int id, int x, int y) {}

    /** An item on the ground in view. */
    record Lying(int id, int x, int y) {}

    /**
     * What the frames read so far say of the world about this player, kept by the reader as they come so that no
     * {@link #await} loses it: its tile (191), the NPCs in view (79), the items on the ground in view (99), every
     * server message's text (131), how often it was told its inventory changed (53, 90, 123) and its death (83).
     */
    static final class Seen {
        /** Whether a ground item's entry carries a note flag: a world with bank notes. */
        private final boolean notes;
        private int x;
        private int y;
        private final List<Npc> npcs = new ArrayList<>();
        private final List<Lying> lying = new ArrayList<>();
        private final List<String> messages = new ArrayList<>();
        private final List<String> boxes = new ArrayList<>();
        /** The opcodes of the last frames read, oldest first, for a failure's message. */
        private final java.util.ArrayDeque<Integer> lately = new java.util.ArrayDeque<>();
        private int packChanges;
        private boolean died;
        /** The tile this player stood on when it was told it died: where what it held was dropped. */
        private int diedX;
        private int diedY;

        Seen(boolean notes) {
            this.notes = notes;
        }

        synchronized void frame(int opcode, byte[] b) {
            if (lately.size() == 40) {
                lately.poll();
            }
            lately.add(opcode);
            switch (opcode) {
                case 191 -> {
                    if (b.length < 3) {
                        return;
                    }
                    Bits r = new Bits(b);
                    x = r.read(11);
                    y = r.read(13);
                }
                case 79 -> {
                    if (b.length > 0) {
                        npcs(new Bits(b));
                    }
                }
                case 99 -> lying(b);
                case 53, 90, 123 -> packChanges++;
                case 83 -> {
                    died = true;
                    diedX = x;
                    diedY = y;
                }
                case 89, 222 -> boxes.add(new String(b, 0, b.length > 0 && b[b.length - 1] == 10 ? b.length - 1 : b.length,
                        StandardCharsets.UTF_8));
                case 131 -> {
                    if (b.length < 6) {
                        return;
                    }
                    int end = 6;
                    while (end < b.length && b[end] != 10) {
                        end++;
                    }
                    messages.add(new String(b, 6, end - 6, StandardCharsets.UTF_8));
                }
                default -> {}
            }
        }

        /**
         * 79 (GameStateUpdater.java:144-287): the known NPCs in the order they were added, each kept, moved, turned or
         * removed, then the new ones with their index, offsets from this player, sprite and id.
         */
        private void npcs(Bits r) {
            int known = r.read(8);
            List<Npc> kept = new ArrayList<>();
            for (int i = 0; i < known; i++) {
                Npc n = i < npcs.size() ? npcs.get(i) : null;
                if (r.read(1) == 1) {
                    if (r.read(1) == 0) {
                        int step = r.read(3);
                        if (n != null) {
                            n = new Npc(n.index(), n.id(), n.x() + STEP_X[step], n.y() + STEP_Y[step]);
                        }
                    } else if (r.read(2) == 3) {
                        n = null;
                    } else {
                        r.read(2);
                    }
                }
                if (n != null) {
                    kept.add(n);
                }
            }
            npcs.clear();
            npcs.addAll(kept);
            while (r.left() >= 38) {
                int index = r.read(12);
                int nx = x + offset(r.read(6));
                int ny = y + offset(r.read(6));
                r.read(4);
                npcs.add(new Npc(index, r.read(10), nx, ny));
            }
        }

        /** A 6-bit mob offset: 0 to 31 as it is, 32 to 63 less 64 (DataConversions.getMobCoordOffset). */
        private static int offset(int v) {
            return v > 31 ? v - 64 : v;
        }

        /** The step each walking sprite stands for ({@code Formulae.getDirection}). */
        private static final int[] STEP_X = {0, 1, 1, 1, 0, -1, -1, -1};
        private static final int[] STEP_Y = {-1, -1, 0, 1, 1, 1, 0, -1};

        /** 99: a tile cleared (255 and its offsets), an item gone (its id + 32768) or one placed, each at an offset. */
        private void lying(byte[] b) {
            int entry = notes ? 5 : 4;
            int p = 0;
            while (p < b.length) {
                if ((b[p] & 0xFF) == 255) {
                    if (p + entry - 1 > b.length) {
                        break;
                    }
                    int gx = x + b[p + 1];
                    int gy = y + b[p + 2];
                    lying.removeIf(l -> l.x() == gx && l.y() == gy);
                    p += entry - 1;
                } else {
                    if (p + entry > b.length) {
                        break;
                    }
                    int id = (b[p] & 0xFF) << 8 | b[p + 1] & 0xFF;
                    Lying l = new Lying(id & 0x7FFF, x + b[p + 2], y + b[p + 3]);
                    if (id >= 32768) {
                        lying.remove(l);
                    } else {
                        lying.add(l);
                    }
                    p += entry;
                }
            }
        }

        synchronized int x() {
            return x;
        }

        synchronized int y() {
            return y;
        }

        /** The NPCs of the id in view. */
        synchronized List<Npc> npcs(int id) {
            return npcs.stream().filter(n -> n.id() == id).toList();
        }

        /** The server index of the nearest NPC of the id in view, or -1. */
        synchronized int npc(int id) {
            Npc nearest = null;
            for (Npc n : npcs) {
                if (n.id() == id && (nearest == null || distance(n) < distance(nearest))) {
                    nearest = n;
                }
            }
            return nearest == null ? -1 : nearest.index();
        }

        private int distance(Npc n) {
            return Math.max(Math.abs(n.x() - x), Math.abs(n.y() - y));
        }

        /** The first item of the id lying in view, or null. */
        synchronized Lying lying(int id) {
            for (Lying l : lying) {
                if (l.id() == id) {
                    return l;
                }
            }
            return null;
        }

        /** Whether an item of the id lies in view on the tile. */
        synchronized boolean lying(int id, int x, int y) {
            return lying.contains(new Lying(id, x, y));
        }

        /** The first server message holding {@code text}, or null. */
        synchronized String heard(String text) {
            for (String m : messages) {
                if (m.contains(text)) {
                    return m;
                }
            }
            return null;
        }

        /** The boxes shown, a big one's or a small one's text, in order. */
        synchronized List<String> boxes() {
            return List.copyOf(boxes);
        }

        synchronized boolean died() {
            return died;
        }

        synchronized int diedX() {
            return diedX;
        }

        synchronized int diedY() {
            return diedY;
        }

        synchronized int packChanges() {
            return packChanges;
        }

        synchronized String describe() {
            return "at " + x + ", " + y + ", NPCs " + npcs + ", lying " + lying + ", heard " + messages + ", last frames " + lately;
        }
    }

    /** A frame's bits as {@code PacketBuilder.writeBits} wrote them, most significant first. */
    private static final class Bits {
        private final byte[] b;
        private int pos;

        Bits(byte[] b) {
            this.b = b;
        }

        int left() {
            return b.length * 8 - pos;
        }

        int read(int n) {
            int v = 0;
            for (int i = 0; i < n; i++) {
                v = v << 1 | (b[pos >> 3] >> (7 - (pos & 7)) & 1);
                pos++;
            }
            return v;
        }
    }

    final String name;
    /** Set before the login's answer is read; a world without bank notes by default. */
    Seen seen = new Seen(false);
    private final Socket socket;
    private final DataInputStream in;
    private final OutputStream out;
    private final LinkedBlockingQueue<Frame> frames = new LinkedBlockingQueue<>();
    private Thread reader;

    private Client(String name, Socket socket) throws IOException {
        this.name = name;
        this.socket = socket;
        this.in = new DataInputStream(socket.getInputStream());
        this.out = socket.getOutputStream();
    }

    /** Connects and reads the session id. */
    static Client connect(int port, String name) throws IOException {
        return connectFrom(port, name, "127.0.0.1");
    }

    /**
     * From {@code from}, a loopback address: the server sees the player at that address, and only 127.0.0.1 is exempt
     * from the per-IP limits (LoginRequest.java:249).
     */
    static Client connectFrom(int port, String name, String from) throws IOException {
        Socket s = new Socket(java.net.InetAddress.getByName("127.0.0.1"), port, java.net.InetAddress.getByName(from), 0);
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        Client c = new Client(name, s);
        c.in.readFully(new byte[4]);
        return c;
    }

    static byte[] frame(int opcode, byte... payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    static byte[] loginFrame(String name, String password, RsaKeys keys) throws IOException {
        return loginFrame(name, password, keys, 0);
    }

    /** {@link #loginFrame(String, String, RsaKeys)} with the client's uid {@code uid}. */
    static byte[] loginFrame(String name, String password, RsaKeys keys, long uid) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(CUSTOM_CLIENT);
        d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(1);
        byte[] padded = String.format("%-20s", password).getBytes(StandardCharsets.ISO_8859_1);
        byte[] block = new BigInteger(1, padded).modPow(keys.exponent(), keys.modulus()).toByteArray();
        d.writeShort(block.length);
        d.write(block);
        // The details block: upstream closes the connection unanswered on an empty one (LoginPacketHandler.java:494-496).
        byte[] details = new BigInteger(1, "test client".getBytes(StandardCharsets.ISO_8859_1)).modPow(keys.exponent(), keys.modulus())
                .toByteArray();
        d.writeShort(details.length);
        d.write(details);
        d.writeLong(uid);
        writeLimitations(d);
        return frame(0, b.toByteArray());
    }

    /**
     * The limitations block the custom client puts after the uid on every login (mudclient.java:15028-15052), read by
     * LoginPacketHandler.java:509-534. Without it a 10010 client's limits stay 0, as {@code setKnownLimitations} has no
     * branch for a version past 235 (ClientLimitations.java:31-205), and every item past id 0 is shown as an unobtanium
     * placeholder (Item.java:154-162). The values are past every definition of the worlds the tests boot.
     */
    private static void writeLimitations(DataOutputStream d) throws IOException {
        d.writeShort(1000); // animations
        d.writeInt(5000); // items
        d.writeInt(5000); // NPCs
        d.writeInt(5000); // scenery
        d.writeShort(100); // prayers
        d.writeShort(100); // spells
        d.writeByte(17); // skills
        d.writeShort(100); // roofs
        d.writeShort(100); // textures
        d.writeShort(100); // tiles
        d.writeInt(5000); // boundaries
        d.writeByte(1); // tele bubbles
        d.writeShort(100); // projectile sprites
        d.writeInt(100); // skin colours
        d.writeInt(100); // hair colours
        d.writeInt(100); // clothing colours
        d.writeShort(100); // quests
        d.writeInt(0); // sounds
        d.writeByte(0); // mod sprites
        d.writeByte(20); // dialogue options
        d.writeInt(5000); // bank items
        d.write("test\n".getBytes(StandardCharsets.ISO_8859_1)); // the map hash
        d.writeByte(0); // not Android
    }

    /** Sends the login; once answered, a success starts reading the server's frames. */
    void sendLogin(String password, RsaKeys keys) throws IOException {
        write(loginFrame(name, password, keys));
    }

    /** The login's answer; a success starts reading the server's frames. */
    int answer() throws IOException {
        int response = in.read();
        if ((response & 0x40) != 0) {
            startReading();
        }
        return response;
    }

    private void startReading() {
        reader = Thread.ofVirtual().name("client " + name).start(() -> {
            try {
                socket.setSoTimeout(0);
                while (true) {
                    int length = in.readUnsignedShort();
                    int opcode = in.readUnsignedByte();
                    byte[] payload = new byte[length - 3];
                    in.readFully(payload);
                    seen.frame(opcode, payload);
                    frames.add(new Frame(opcode, payload));
                }
            } catch (EOFException e) {
                frames.add(Frame.END);
            } catch (IOException e) {
                frames.add(Frame.END);
            }
        });
    }

    /** Whether the connection ends before anything after the login's answer comes, within {@code within}. */
    boolean endsAfterAnswer(Duration within) throws IOException {
        socket.setSoTimeout((int) within.toMillis());
        return in.read() == -1;
    }

    /** Whole frames, one writer at a time: a test's sends and the keeping alive's heartbeats. */
    synchronized void write(byte[] bytes) throws IOException {
        out.write(bytes);
        out.flush();
    }

    void send(int opcode, byte... payload) throws IOException {
        write(frame(opcode, payload));
    }

    void heartbeat() throws IOException {
        send(HEARTBEAT);
    }

    void addFriend(String friend) throws IOException {
        send(ADD_FRIEND, (friend + "\n").getBytes(StandardCharsets.ISO_8859_1));
    }

    void removeFriend(String friend) throws IOException {
        send(REMOVE_FRIEND, (friend + "\n").getBytes(StandardCharsets.ISO_8859_1));
    }

    /** 218 with the friend's name and the enciphered line (ChatCipher), as the custom client sends it. */
    void privateMessage(String friend, String message) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write((friend + "\n").getBytes(StandardCharsets.ISO_8859_1));
        b.write(ChatCipher.encode(message));
        send(PRIVATE_MESSAGE, b.toByteArray());
    }

    /** The next frame that matches, heartbeating every second meanwhile; null if none came in time or the connection ended. */
    Frame await(Predicate<Frame> match, Duration within) throws IOException, InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        long nextBeat = System.nanoTime();
        while (System.nanoTime() < deadline) {
            if (System.nanoTime() >= nextBeat) {
                try {
                    heartbeat();
                } catch (IOException e) {
                    // the server closed: what is queued still counts
                }
                nextBeat = System.nanoTime() + TimeUnit.SECONDS.toNanos(1);
            }
            Frame f = frames.poll(100, TimeUnit.MILLISECONDS);
            if (f == Frame.END) {
                frames.add(Frame.END);
                return null;
            }
            if (f != null && match.test(f)) {
                return f;
            }
        }
        return null;
    }

    /**
     * Asks to log out once a second until the server confirms and closes. A logout within three seconds of the login
     * is refused: a player's last exchange time starts at its creation (Player.java:135), and the logout waits three
     * seconds past it (Player.java:831-834).
     */
    boolean logOut(Duration within) throws IOException, InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        while (System.nanoTime() < deadline) {
            try {
                send(LOGOUT);
            } catch (IOException e) {
                break;
            }
            Frame f = await(fr -> fr.opcode() == LOGGED_OUT, Duration.ofSeconds(1));
            if (f != null) {
                return await(fr -> false, Duration.ofSeconds(5)) == null && ended();
            }
            if (ended()) {
                break;
            }
        }
        return ended();
    }

    boolean ended() {
        return frames.contains(Frame.END);
    }

    @Override
    public void close() throws IOException {
        socket.close();
        if (reader != null) {
            try {
                reader.join(2000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
    }
}
