package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.login.Logins;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/** The login below 93 as LoginPacketHandler.java:117-141 and :403-465 at 273e630b6 read it. */
class LoginBlockTest {

    /** The name's hash, the password padded to 20, the protocol short, and {@code extra} bytes after. */
    private static byte[] login(String user, String password, int protocol, int extra) {
        ByteBuffer b = ByteBuffer.allocate(30 + extra);
        b.putLong(Logins.usernameToHash(user));
        b.put(String.format("%-20s", password).getBytes(StandardCharsets.ISO_8859_1));
        b.putShort((short) protocol);
        return b.array();
    }

    @Test
    void aLoginGivesItsNameItsPasswordAndItsProtocolsVersion() {
        for (int extra : new int[] {0, 4, 8}) {
            byte[] p = login("Zezima", "hunter2", 69, extra);
            LoginBlock b = LoginBlock.parse(p, p.length);
            assertEquals(69, b.version(), extra + " bytes after");
            assertEquals("Zezima", b.username());
            assertEquals("hunter2", b.password());
        }
    }

    /** {@code getVersion} (:971-1001): 1 to 6 name the client guessed at, 61 to 5235 themselves. */
    @Test
    void theProtocolShortGoesThroughGetVersion() {
        int[][] cases = {{1, 14}, {2, 16}, {3, 23}, {4, 26}, {5, 38}, {6, 39}, {7, 7}, {61, 61}, {69, 69}, {5235, 5235}, {5236, 5236}};
        for (int[] c : cases) {
            byte[] p = login("a", "b", c[0], 0);
            assertEquals(c[1], LoginBlock.parse(p, p.length).version(), "protocol " + c[0]);
        }
    }

    /** Below 30 bytes no layout reads it (:403); a version of 93 or more is another layout's. */
    @Test
    void otherLayoutsAreNotThis() {
        assertNull(LoginBlock.parse(new byte[29], 29));
        byte[] p = new byte[32];
        p[0] = 0;
        p[1] = (byte) 140;
        assertNull(LoginBlock.parse(p, p.length), "a short version of 140");
    }
}
