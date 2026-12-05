package fastrsc.server.login;

import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.function.UnaryOperator;

/**
 * A custom client's login packet (LoginPacketHandler.java:476-570, the inauthentic branch): the reconnect flag, the client
 * version, the username, and the password, plain or in an RSA block, then after the details block the uid and the
 * client's limitations.
 *
 * @param limits the bytes after the uid, the limitations as the packet carries them (LoginPacketHandler.java:509-535);
 *     empty when it ends at the uid
 */
public record CustomLogin(boolean reconnecting, int version, String username, String password, long uid, byte[] limits) {

    /**
     * Null where upstream's handler throws: a read past the packet's end, the uid's included (the ByteBuf's
     * IndexOutOfBoundsException, Packet.java:107-150), or an empty RSA block. The caller then closes the connection
     * unanswered, as the channel's exception handler does (RSCConnectionHandler.java:154-173). {@code decryptRsa} is
     * {@code Crypto.decryptRSA}.
     */
    public static CustomLogin parse(byte[] payload, UnaryOperator<byte[]> decryptRsa) {
        try {
            DataInputStream in = new DataInputStream(new ByteArrayInputStream(payload));
            boolean reconnecting = in.readByte() == 1;
            int clientVersion = in.readInt();
            String username = line(in).trim();
            String password = "";
            if (clientVersion < 10010 || clientVersion == 10069) {
                password = line(in).trim();
            } else {
                byte encryption = in.readByte();
                if (encryption == 0) {
                    password = line(in).trim();
                } else if (encryption == 1) {
                    byte[] block = new byte[in.readUnsignedShort()];
                    in.readFully(block);
                    byte[] login = decryptRsa.apply(block);
                    // The password block is always 20 characters, space padded; a shorter one is caught and logged, the
                    // password left empty (LoginPacketHandler.java:486-494).
                    if (login.length >= 20) {
                        password = new String(login, 0, 20, StandardCharsets.UTF_8).trim();
                    }
                    // The details block, which upstream decrypts only to log it (LoginPacketHandler.java:494-501): an empty
                    // one is a zero-length BigInteger, which throws (Crypto.java:88-91); any other decrypts.
                    int details = in.readUnsignedShort();
                    if (details == 0) {
                        return null;
                    }
                    in.skipNBytes(details);
                }
            }
            long uid = in.readLong();
            byte[] limits = Arrays.copyOfRange(payload, payload.length - in.available(), payload.length);
            return new CustomLogin(reconnecting, clientVersion, username, password, uid, limits);
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    /** {@code LoginPacketHandler.getString}: bytes up to a newline, each byte a char, sign included. */
    public static String line(DataInputStream in) {
        StringBuilder b = new StringBuilder();
        try {
            while (in.available() > 0) {
                byte c = in.readByte();
                if (c == 10) {
                    break;
                }
                b.append((char) c);
            }
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
        return b.toString();
    }
}
