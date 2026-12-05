package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Outbox;
import java.util.HexFormat;
import org.junit.jupiter.api.Test;

/**
 * A 69 client's player chat, a deliberate deviation (design §2, U49): the text after its length, as its NPC chat is
 * (GameStateUpdater.java:516-518). Upstream adds the line as an {@code RSCString} (:796), which 69's generator has no
 * case for, so the entry goes without its text (Payload69Generator.java:307-325).
 */
class ChatTest {

    @Test
    void aPlayersLineIsItsLengthAndItsText() {
        Outbox o = new Outbox();
        Revision.layout().writeChat(o, "Hello there");
        assertEquals("0b" + HexFormat.of().formatHex("Hello there".getBytes()), HexFormat.of().formatHex(o.take()));
    }
}
