package fastrsc.server.protocol.rev203;

import fastrsc.server.protocol.AuthenticLogin;
import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.util.function.UnaryOperator;

/**
 * An authentic client's login packet from 178 to 204 (LoginPacketHandler.java:234-315): the reconnect flag and the
 * version, two bytes skipped, then one RSA block, the rest of the packet: a check byte (10, not enforced), the four ISAAC
 * keys, a uid the server does not use, the username and the password, each up to a newline. No session id is checked.
 *
 * @param version the client version as the packet gives it (LoginPacketHandler.java:117-141)
 * @param username trimmed; the login request sanitizes it
 * @param password trimmed; what was read when the block ended before its newline, as the handler's catch leaves it
 *     (:265-271)
 */
public record LoginBlock(int version, int[] keys, String username, String password) {

    /**
     * Reads the packet as the handler does; {@code decryptRsa} is {@code Crypto.decryptRSA}. What the handler reads past
     * the end throws, as there (the username's newline included, :256-260), and the connection's exception handler closes
     * it. Null for a version outside 178 to 204.
     *
     * @param length {@code Packet.getLength}, which picks the oldest clients' layouts by size (:120-128)
     */
    public static LoginBlock parse(byte[] payload, int length, UnaryOperator<byte[]> decryptRsa) {
        ByteBuffer in = ByteBuffer.wrap(payload);
        int version = AuthenticLogin.version(in, length);
        if (version <= 177 || version > 204) {
            return null;
        }
        in.getShort();
        byte[] rsa = new byte[in.remaining()];
        in.get(rsa);
        ByteBuffer block = ByteBuffer.wrap(decryptRsa.apply(rsa));
        block.get();
        int[] keys = new int[4];
        for (int i = 0; i < 4; i++) {
            keys[i] = block.getInt();
        }
        block.getInt();
        StringBuilder b = new StringBuilder();
        char c;
        while ((c = (char) (block.get() & 0xFF)) != 10) {
            b.append(c);
        }
        String username = b.toString().trim();
        b.setLength(0);
        try {
            while ((c = (char) (block.get() & 0xFF)) != 10) {
                b.append(c);
            }
        } catch (BufferUnderflowException e) {
            // the handler's catch: the password is what was read
        }
        return new LoginBlock(version, keys, username, b.toString().trim());
    }
}
