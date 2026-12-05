package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Outbox;
import java.util.HexFormat;
import org.junit.jupiter.api.Test;

/**
 * A 69 client's player chat, a deliberate deviation (design §2, U49): the text after its length, as its NPC chat is.
 */
class ChatTest {

    @Test
    void aPlayersLineIsItsLengthAndItsText() {
        Outbox o = new Outbox();
        Revision.layout().writeChat(o, "Hello there");
        assertEquals("0b" + HexFormat.of().formatHex("Hello there".getBytes()), HexFormat.of().formatHex(o.take()));
    }
}
