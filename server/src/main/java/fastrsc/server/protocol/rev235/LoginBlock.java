package fastrsc.server.protocol.rev235;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.function.UnaryOperator;

/**
 * An authentic client's login packet past 204 (LoginPacketHandler.java:105-196): the reconnect flag and the
 * version, then an RSA block (a check byte, the four ISAAC keys, the password space-padded to 20, five nonces
 * and a sixth of three bytes) and an XTEA block under those keys (a byte, six more nonces, the username).
 *
 * @param version the client version as the packet gives it (LoginPacketHandler.java:117-141)
 * @param password trimmed; "" when the block is too short for it, as the handler's catch leaves it (:160-168)
 * @param username as the block holds it, padding and all (:186-192); the login request sanitizes it
 */
public record LoginBlock(int version, int[] keys, String password, int[] nonces, String username) {

    /**
     * Reads the packet as the handler does; {@code decryptRsa} is {@code Crypto.decryptRSA}. What the handler reads
     * past the end of a block throws, as there, and the connection's exception handler closes it. Null for a
     * version of 204 or below, whose logins are other layouts.
     *
     * @param length {@code Packet.getLength}, which picks the oldest clients' layouts by size (:120-128)
     */
    public static LoginBlock parse(byte[] payload, int length, UnaryOperator<byte[]> decryptRsa) {
        ByteBuffer in = ByteBuffer.wrap(payload);
        int version = fastrsc.server.protocol.AuthenticLogin.version(in, length);
        if (version <= 204) {
            return null;
        }
        byte[] rsa = new byte[in.getShort() & 0xFFFF];
        in.get(rsa);
        byte[] block = decryptRsa.apply(rsa);
        int[] keys = new int[4];
        for (int i = 0; i < 4; i++) {
            keys[i] = intAt(block, 1 + i * 4);
        }
        String password = "";
        if (block.length >= 37) {
            password = new String(block, 17, 20, StandardCharsets.UTF_8).trim();
        }
        int[] nonces = new int[12];
        for (int i = 0; i < 5; i++) {
            nonces[i] = intAt(block, 38 + i * 4);
        }
        nonces[5] = (block[58] & 0xFF) << 16 | (block[59] & 0xFF) << 8 | block[60] & 0xFF;
        byte[] xtea = new byte[in.getShort() & 0xFFFF];
        in.get(xtea);
        byte[] plain = decryptXtea(xtea, keys);
        for (int i = 0; i < 6; i++) {
            nonces[i + 6] = intAt(plain, 1 + i * 4);
        }
        String username = plain.length >= 25 ? new String(plain, 25, plain.length - 25, StandardCharsets.UTF_8) : "";
        return new LoginBlock(version, keys, password, nonces, username);
    }

    /** {@code bytesToInt} (LoginPacketHandler.java:44-50). */
    private static int intAt(byte[] b, int at) {
        return (b[at] & 0xFF) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | b[at + 3] & 0xFF;
    }

    /** {@code Crypto.decryptXTEA} (Crypto.java:62-87): 32 rounds over each whole eight bytes, the rest copied as it is. */
    static byte[] decryptXtea(byte[] data, int[] keys) {
        final int delta = 0x9e3779b9;
        byte[] out = new byte[data.length];
        ByteBuffer input = ByteBuffer.wrap(data);
        ByteBuffer output = ByteBuffer.wrap(out);
        for (int i = 0; i < data.length / 8; i++) {
            int v0 = input.getInt();
            int v1 = input.getInt();
            int sum = 32 * delta;
            for (int j = 0; j < 32; j++) {
                v1 -= (((v0 << 4) ^ (v0 >>> 5)) + v0) ^ (sum + keys[(sum >>> 11) & 3]);
                sum -= delta;
                v0 -= (((v1 << 4) ^ (v1 >>> 5)) + v1) ^ (sum + keys[sum & 3]);
            }
            output.putInt(v0);
            output.putInt(v1);
        }
        output.put(input);
        return out;
    }

    /**
     * {@code LoginLog.toNonceString} (queries/logging/LoginLog.java:43-55): each nonce's {@code Integer.toHexString},
     * end to end, the unique key a login of the same nonces is refused on (LoginRequest.java:270-273).
     */
    public String nonceString() {
        StringBuilder s = new StringBuilder();
        for (int n : nonces) {
            s.append(Integer.toHexString(n));
        }
        return s.toString();
    }
}
