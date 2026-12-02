package fastrsc.server.protocol;

import java.nio.ByteBuffer;

/** The version an authentic client's login packet carries, which picks its layout. */
public final class AuthenticLogin {

    private AuthenticLogin() {}

    /** A retro layout, told by its length alone (LoginPacketHandler.java:120-128). */
    public static final int RETRO = -1;

    /**
     * The version, as LoginPacketHandler.java:113-141 reads it off the payload's start, leaving {@code in} after it:
     * {@link #RETRO} for a payload of 30, 34 or 38; two bytes not a reconnect flag and a 0 are a version of 93 to 177;
     * else the flag, then a byte of 1 to 204 is the version, and any other byte and a short make one past 204.
     *
     * @param length {@code Packet.getLength}
     */
    public static int version(ByteBuffer in, int length) {
        int info = in.get() & 0xFF;
        int info2 = in.get() & 0xFF;
        if (length == 30 || length == 34 || length == 38) {
            return RETRO;
        }
        if (!((info == 0 || info == 1) && info2 == 0)) {
            return info << 8 | info2;
        }
        int info3 = in.get() & 0xFF;
        if (info3 != 0 && info3 <= 204) {
            return info3;
        }
        return info3 << 16 | in.getShort();
    }
}
