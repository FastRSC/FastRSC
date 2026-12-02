package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.login.Logins;
import fastrsc.server.protocol.Inbound;
import java.nio.ByteBuffer;
import org.junit.jupiter.api.Test;

/**
 * A 69 or 38 client's private message of 128 characters or more, a deliberate deviation (design §2, U50): its length byte is
 * read unsigned. Upstream reads it signed (Payload69Parser.java:272-273, Payload38Parser.java:272-273), so such a
 * message reads as none.
 */
class PrivateMessageTest {

    private static byte[] privateMessage(String to, String text) {
        return ByteBuffer.allocate(9 + text.length()).putLong(Logins.usernameToHash(to)).put((byte) text.length())
                .put(text.getBytes(java.nio.charset.StandardCharsets.ISO_8859_1)).array();
    }

    @Test
    void aMessageOf150CharactersIsReadWhole() {
        String text = "w".repeat(150);
        Inbound.Friend f = (Inbound.Friend) Parser.parse(28, privateMessage("zezima", text));
        assertEquals("Zezima", f.player());
        assertEquals(text, f.message());
    }

    @Test
    void aMessageOf127CharactersIsReadAsBefore() {
        String text = "v".repeat(127);
        assertEquals(text, ((Inbound.Friend) Parser.parse(28, privateMessage("zezima", text))).message());
    }
}
