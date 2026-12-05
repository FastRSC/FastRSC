package fastrsc.server.login;

import fastrsc.server.protocol.rev177.LoginBlock;
import java.nio.ByteBuffer;
import java.util.function.UnaryOperator;

/**
 * An authentic client's registration (LoginPacketHandler.java:581-728), its name sanitized as
 * {@code CharacterCreateRequest}'s constructor does (CharacterCreateRequest.java:38-48).
 *
 * @param version the client version the answer is translated for: 38 for the packet of 80 bytes and 74 for the one of
 *     32 (LoginPacketHandler.java:601, :615), else the packet's own
 * @param arrival the order the pass handed it over in, behind the username in the batch's sort
 */
public record AuthenticRegisterRequest(Session session, String username, String password, int version, long arrival)
        implements ExecutorRequest {

    /**
     * A registration packet as the handler read it.
     *
     * @param before what the handler writes once the packet is read: {@code 00 00} for the packets of 80 and 32 bytes
     *     (LoginPacketHandler.java:598, :612), {@code 00} for the RSA layouts (:663, :717)
     * @param blocks an RSA layout, which is answered UNSUCCESSFUL and closed when it is not queued (:668-671, :722-725);
     *     the others are left unanswered then (:600-603, :614-617)
     * @param errored a password block failed
     */
    public record Read(AuthenticRegisterRequest request, byte[] before, boolean blocks, boolean errored) {}

    /**
     * Reads the packet as the handler does, its layout picked by its length and then its version: 80 bytes are 38's (the
     * name's hash, the password on 20 bytes, an email on 40, three ints; mudclient38-deob GameConnection.java:77-95), 32
     * bytes the layout upstream guesses for 73 to 92 (the hash, the password, an int), any other a version and then, at
     * 204 and above, the hash, three password blocks and an int (RSC+ AccountManagement.java:89-114) or, at 177 and
     * below, the same with a refer id after the hash past 135 (mudclient177-deob GameConnection.java:301-306). What the
     * handler reads past the packet's end throws, as an empty block does (Crypto.java:91), before anything is written.
     * Null from 178 to 203, which no branch takes (LoginPacketHandler.java:622, :672). The 80-byte layout's email, which
     * upstream stores with the account (:601, CharacterCreateRequest.java:295-297), is read and dropped: the store keeps
     * none, as for a custom client's registration.
     *
     * @param length {@code Packet.getLength}
     * @param serverSessionId the connection's session id, -1 while it has none (:631, :684)
     */
    public static Read parse(Session session, byte[] payload, int length, UnaryOperator<byte[]> decryptRsa, int serverSessionId,
            long arrival) {
        ByteBuffer in = ByteBuffer.wrap(payload);
        if (length == 80 || length == 32) {
            String username = Logins.hashToUsername(in.getLong());
            String password = string(in, 20).trim();
            if (length == 80) {
                string(in, 40);
                in.getInt();
                in.getInt();
            }
            in.getInt();
            return new Read(new AuthenticRegisterRequest(session, Logins.sanitize(username), password, length == 80 ? 38 : 74,
                    arrival), new byte[] {0, 0}, false, false);
        }
        int version = in.getShort() & 0xFFFF;
        if (version > 177 && version < 204) {
            return null;
        }
        String username = Logins.hashToUsername(in.getLong());
        if (version <= 177 && version > 135) {
            in.getShort();
        }
        LoginBlock.Password password = LoginBlock.password(in, decryptRsa, serverSessionId);
        in.getInt();
        return new Read(new AuthenticRegisterRequest(session, Logins.sanitize(username), password.text(), version, arrival),
                new byte[] {0}, true, password.errored());
    }

    /** {@code Packet.readString(len)} (Packet.java:189-195): each byte a char, up to {@code len} of what is left. */
    private static String string(ByteBuffer in, int len) {
        StringBuilder s = new StringBuilder(len);
        for (int i = 0; i < len && in.hasRemaining(); i++) {
            s.append((char) in.get());
        }
        return s.toString();
    }

    @Override
    public String orderKey() {
        return username;
    }
}
