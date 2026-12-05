package fastrsc.harness.deployment;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.ChatCipher;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;

/**
 * A scripted custom client on one recorded connection: the session id, the login (LoginPacketHandler.java:476-535, the
 * password in an RSA block), then the server's frames, each a u16 length counting itself and the opcode
 * (RSCProtocolEncoderMain.java:33-39), the opcode, the payload.
 */
final class Player {

    static final int CUSTOM_CLIENT = 10010;
    static final int ACCOUNT_LOGGEDIN = 4;
    static final int HEARTBEAT = 67;
    static final int LOGOUT = 102;
    static final int PRIVATE_MESSAGE = 218;
    static final int ADD_FRIEND = 195;
    static final int PRIVACY = 64;
    static final int FRIEND_UPDATE = 149;
    static final int MESSAGE_RECEIVED = 120;
    static final int LOGGED_OUT = 4;

    record Frame(int opcode, byte[] payload) {}

    /** A friend update as the custom client reads it (PayloadCustomGenerator.java:529-536). */
    record FriendUpdate(String name, int status, String worldName) {
        static FriendUpdate of(Frame f) {
            byte[] b = f.payload();
            int at = 0;
            int end = next(b, at);
            String name = new String(b, at, end - at, StandardCharsets.UTF_8);
            at = next(b, end + 1) + 1;
            int status = b[at++] & 0xff;
            String world = at < b.length ? new String(b, at, next(b, at) - at, StandardCharsets.UTF_8) : "";
            return new FriendUpdate(name, status, world);
        }

        private static int next(byte[] b, int from) {
            for (int i = from; i < b.length; i++) {
                if (b[i] == 10) {
                    return i;
                }
            }
            return b.length;
        }
    }

    final String name;
    final Recorder.Conn conn;
    private int parsed = -1;
    private final List<Frame> frames = new ArrayList<>();

    Player(String name, Recorder.Conn conn) {
        this.name = name;
        this.conn = conn;
    }

    /** Waits for the session id, then sends the login. */
    void login(String password, RsaKeys keys) throws IOException {
        if (!conn.await(4, Duration.ofSeconds(10))) {
            throw new IOException(name + ": no session id");
        }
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
        d.writeLong(0);
        conn.write(frame(0, b.toByteArray()));
    }

    /** The login's answer, or -1 before it came. */
    int answer() {
        byte[] r = conn.received();
        return r.length > 4 ? r[4] & 0xff : -1;
    }

    boolean loggedIn() {
        int a = answer();
        return a >= 0 && (a & 0x40) != 0;
    }

    /** Every frame the server sent after a successful login's answer. */
    List<Frame> frames() {
        if (!loggedIn()) {
            return List.of();
        }
        byte[] r = conn.received();
        int at = parsed < 0 ? 5 : parsed;
        while (at + 3 <= r.length) {
            int length = ((r[at] & 0xff) << 8) | (r[at + 1] & 0xff);
            if (at + length > r.length) {
                break;
            }
            byte[] payload = new byte[length - 3];
            System.arraycopy(r, at + 3, payload, 0, payload.length);
            frames.add(new Frame(r[at + 2] & 0xff, payload));
            at += length;
        }
        parsed = at;
        return List.copyOf(frames);
    }

    List<FriendUpdate> friendUpdates() {
        return frames().stream().filter(f -> f.opcode() == FRIEND_UPDATE).map(FriendUpdate::of).toList();
    }

    /** The last status this player was told of {@code friend}, or -1. */
    int statusOf(String friend) {
        int s = -1;
        for (FriendUpdate u : friendUpdates()) {
            if (u.name().equalsIgnoreCase(friend)) {
                s = u.status();
            }
        }
        return s;
    }

    String worldOf(String friend) {
        String w = null;
        for (FriendUpdate u : friendUpdates()) {
            if (u.name().equalsIgnoreCase(friend)) {
                w = u.worldName();
            }
        }
        return w;
    }

    long count(int opcode) {
        return frames().stream().filter(f -> f.opcode() == opcode).count();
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

    void send(int opcode, byte... payload) throws IOException {
        conn.write(frame(opcode, payload));
    }

    void heartbeat() throws IOException {
        send(HEARTBEAT);
    }

    void addFriend(String friend) throws IOException {
        send(ADD_FRIEND, (friend + "\n").getBytes(StandardCharsets.ISO_8859_1));
    }

    /** 218 with the friend's name and the enciphered line (ChatCipher), as the custom client sends it. */
    void privateMessage(String friend, String message) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write((friend + "\n").getBytes(StandardCharsets.ISO_8859_1));
        b.write(ChatCipher.encode(message));
        send(PRIVATE_MESSAGE, b.toByteArray());
    }

    /** 64: block chat, block private messages (0 none, 1 non-friends, 2 all), block trade, block duel. */
    void blockPrivate(int setting) throws IOException {
        send(PRIVACY, (byte) 0, (byte) setting, (byte) 0, (byte) 0);
    }

    void logout() throws IOException {
        send(LOGOUT);
    }
}
