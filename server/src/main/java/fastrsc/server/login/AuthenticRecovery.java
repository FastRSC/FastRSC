package fastrsc.server.login;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.function.UnaryOperator;

/**
 * An authentic client's RECOVERY_ATTEMPT as upstream's handler reads it (LoginPacketHandler.java:863-938).
 *
 * @param username the name the hash gives, not sanitized, as the handler passes it on (:865-866, :943)
 * @param oldPassword the first 20 of the 42 password characters, trimmed (:899)
 * @param newPassword the other 22, trimmed (:900)
 * @param answers the five answers, each its blocks' characters trimmed (:932)
 * @param errored a block failed: not 15 bytes, or not the session id, which the handler answers unsuccessful (:942-947)
 */
record AuthenticRecovery(String username, String oldPassword, String newPassword, String[] answers, boolean errored) {

    /**
     * The longest answer a client sends: the 177 client cuts each to 50 characters, as it does the answers it sets
     * (mudclient177-deob mudclient.java:1762, :2602, :2610), so at most eight blocks.
     */
    static final int ANSWER_MAX = 50;

    /**
     * Reads the packet as the handler does: the name's hash, the random.dat int, six RSA blocks of the two passwords held
     * to {@code serverSessionId} (-1 for none yet, the first block of 15 bytes giving it), then five answers, each a
     * length and its blocks, each block a length byte and its bytes. What the handler reads past the end throws, as does
     * an empty block (Crypto.java:91) or one that decrypts to fewer than four bytes (:883, :920).
     * <p>
     * Null for an answer longer than {@link #ANSWER_MAX}, read no further: upstream decrypts as many blocks as the length
     * byte asks, up to 37 an answer, 191 a packet, each a private-key operation, and its login rate is counted only after
     * them (:879-938, :942). Such a packet is closed unanswered, as one whose read throws: a
     * deliberate deviation (design §2, D-login-read-rate).
     */
    static AuthenticRecovery read(byte[] payload, UnaryOperator<byte[]> decryptRsa, int serverSessionId) {
        ByteBuffer in = ByteBuffer.wrap(payload);
        String username = Logins.hashToUsername(in.getLong());
        in.getInt();
        int[] session = {serverSessionId};
        boolean errored = false;
        byte[] passwords = new byte[42];
        for (int i = 0; i < 6; i++) {
            byte[] dec = decrypt(in, decryptRsa);
            int received = ByteBuffer.wrap(Arrays.copyOfRange(dec, 4, 8)).getInt();
            if (session[0] == -1 && dec.length == 15) {
                session[0] = received;
            } else if (session[0] != received || dec.length != 15) {
                errored = true;
            }
            if (!errored) {
                System.arraycopy(dec, 8, passwords, i * 7, 7);
            }
        }
        String oldPassword = new String(Arrays.copyOfRange(passwords, 0, 20), StandardCharsets.UTF_8).trim();
        String newPassword = new String(Arrays.copyOfRange(passwords, 20, 42), StandardCharsets.UTF_8).trim();
        String[] answers = new String[5];
        for (int i = 0; i < 5; i++) {
            int length = in.get() & 0xFF;
            if (length > ANSWER_MAX) {
                return null;
            }
            int blocks = (int) Math.ceil(length / 7.0);
            byte[] data = new byte[blocks * 7];
            for (int j = 0; j < blocks; j++) {
                byte[] dec = decrypt(in, decryptRsa);
                int received = ByteBuffer.wrap(Arrays.copyOfRange(dec, 4, 8)).getInt();
                if (session[0] != received || dec.length != 15) {
                    errored = true;
                }
                if (!errored) {
                    System.arraycopy(dec, 8, data, j * 7, 7);
                }
            }
            answers[i] = new String(data, StandardCharsets.UTF_8).trim();
        }
        return new AuthenticRecovery(username, oldPassword, newPassword, answers, errored);
    }

    /** One block: its length byte, its bytes, decrypted. */
    private static byte[] decrypt(ByteBuffer in, UnaryOperator<byte[]> decryptRsa) {
        byte[] block = new byte[in.get() & 0xFF];
        in.get(block);
        return decryptRsa.apply(block);
    }
}
