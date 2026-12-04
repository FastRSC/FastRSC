package fastrsc.server.protocol.rev69;

import fastrsc.server.login.Usernames;
import fastrsc.server.protocol.AuthenticLogin;
import java.nio.ByteBuffer;

/**
 * An authentic client's login packet from 14 to 92 (LoginPacketHandler.java:403-465): the username's hash, the password as
 * 20 bytes, a short protocol version, and past 33 bytes four the server ignores, past 37 an int. No crypto.
 *
 * @param version the protocol version as {@code getVersion} reads it: 5 is 38, 6 is 39, 61 to 5235 themselves
 *     (LoginPacketHandler.java:971-1001)
 * @param username the hash's name; the login request sanitizes it
 * @param password the 20 bytes, each a char, trimmed (Packet.java:189-195)
 */
public record LoginBlock(int version, String username, String password) {

    /**
     * Reads the packet as the handler does: a version below 93, from its length or its first bytes (:117-141), and at
     * least 30 bytes. Its reads go on from where the version's ended, the hash's first two bytes the version's. What it
     * reads past the end throws, and the connection's exception handler closes it before the {@code 00 00} is written
     * (:429). Null for any other layout, which a shorter packet is too, answered nothing (:403).
     *
     * @param length {@code Packet.getLength}: 30 is assumed 38, 34 61, 38 74 (:120-128)
     */
    public static LoginBlock parse(byte[] payload, int length) {
        ByteBuffer in = ByteBuffer.wrap(payload);
        int version = AuthenticLogin.version(in, length);
        if (version == AuthenticLogin.RETRO) {
            version = length == 30 ? 38 : length == 34 ? 61 : 74;
        }
        if (version >= 93 || length < 30) {
            return null;
        }
        int info = payload[0] & 0xFF;
        int info2 = payload[1] & 0xFF;
        int info3 = in.getShort();
        int upper = info << 24 | info2 << 16 | info3 & 0xFFFF;
        int lower = in.getInt();
        String username = Usernames.hashToUsername((upper & 0xFFFFFFFFL) << 32 | lower & 0xFFFFFFFFL);
        StringBuilder password = new StringBuilder(20);
        for (int i = 0; i < 20 && in.hasRemaining(); i++) {
            password.append((char) in.get());
        }
        int protocol = in.getShort();
        if (length >= 34) {
            in.getInt();
        }
        if (length >= 38) {
            in.getInt();
        }
        return new LoginBlock(version(protocol), username, password.toString().trim());
    }

    /**
     * {@code getVersion(v, null)} (LoginPacketHandler.java:971-1001): the protocol versions before 61 named by the client
     * they guess at, 61 to 5235 as they are.
     */
    static int version(int protocol) {
        if (protocol >= 61 && protocol <= 5235) {
            return protocol;
        }
        return switch (protocol) {
            case 1 -> 14;
            case 2 -> 16;
            case 3 -> 23;
            case 4 -> 26;
            case 5 -> 38;
            case 6 -> 39;
            default -> protocol;
        };
    }
}
