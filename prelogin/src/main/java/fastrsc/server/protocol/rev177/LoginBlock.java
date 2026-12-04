package fastrsc.server.protocol.rev177;

import fastrsc.server.login.Usernames;
import fastrsc.server.protocol.AuthenticLogin;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.function.UnaryOperator;

/**
 * An authentic client's login packet from 93 to 177 (LoginPacketHandler.java:316-402): the version, past 135 a refer id,
 * the username's hash, then three RSA blocks, each a length byte and the block, whose plaintext is 15 bytes: four the
 * server ignores, the session id, seven characters of the password. Then an int, the hash of the client's random.dat.
 *
 * @param username the hash's name; the login request sanitizes it
 * @param password the 21 characters trimmed
 * @param sessionId the server's session id, or the first block's when the server had none yet (:338-342), which the
 *     player keeps for its security blocks (:389)
 * @param errored a block failed: not 15 bytes, or not the session id; the server answers 100 and closes (:398-401)
 */
public record LoginBlock(int version, String username, String password, int sessionId, boolean errored) {

    /**
     * Reads the packet as the handler does; {@code decryptRsa} is {@code Crypto.decryptRSA}. What the handler reads past
     * the end throws (the random.dat hash included, :358), as does an empty block (Crypto.java:91) or one that decrypts
     * to fewer than four bytes (:336), and the connection's exception handler closes it before the {@code 00} is written
     * (:361). Null for a version outside 93 to 177.
     *
     * @param length {@code Packet.getLength}, which picks the oldest clients' layouts by size (:120-128)
     * @param serverSessionId the connection's session id, -1 while it has none (:328)
     */
    public static LoginBlock parse(byte[] payload, int length, UnaryOperator<byte[]> decryptRsa, int serverSessionId) {
        ByteBuffer in = ByteBuffer.wrap(payload);
        int version = AuthenticLogin.version(in, length);
        if (version < 93 || version > 177) {
            return null;
        }
        if (version > 135) {
            in.getShort();
        }
        String username = Usernames.hashToUsername(in.getLong());
        Password password = password(in, decryptRsa, serverSessionId);
        in.getInt();
        return new LoginBlock(version, username, password.text(), password.sessionId(), password.errored());
    }

    /**
     * A password as these clients send it, in a login and in a registration alike (LoginPacketHandler.java:323-356,
     * :626-659, :679-713).
     *
     * @param text the 21 characters trimmed
     * @param sessionId the server's session id, or the first block's when the server had none yet
     * @param errored a block failed: not 15 bytes, or not the session id
     */
    public record Password(String text, int sessionId, boolean errored) {}

    /** The three RSA blocks at {@code in}, each a length byte and the block, held to {@code serverSessionId} (-1 for none yet). */
    public static Password password(ByteBuffer in, UnaryOperator<byte[]> decryptRsa, int serverSessionId) {
        int session = serverSessionId;
        boolean errored = false;
        byte[] passData = new byte[21];
        for (int i = 0; i < 3; i++) {
            byte[] block = new byte[in.get() & 0xFF];
            in.get(block);
            byte[] dec = decryptRsa.apply(block);
            int received = ByteBuffer.wrap(Arrays.copyOfRange(dec, 4, 8)).getInt();
            if (session == -1 && dec.length == 15) {
                session = received;
            } else if (session != received || dec.length != 15) {
                errored = true;
            }
            if (!errored) {
                System.arraycopy(dec, 8, passData, i * 7, 7);
            }
        }
        return new Password(new String(passData, StandardCharsets.UTF_8).trim(), session, errored);
    }
}
