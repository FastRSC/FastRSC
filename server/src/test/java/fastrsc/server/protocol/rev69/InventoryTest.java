package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A 69 client's inventory, a deliberate deviation (design §2, U48): the player's own items, as the loop upstream has commented
 * out writes them (Payload69Generator.java:239-251), where upstream sends item ids 0 to 34 whatever the player holds
 * (:229-238). Each id in 10 bits, then whether it is worn in a bit for a wieldable one and its amount in 16 bits for a
 * stackable one, after SEND_INVENTORY_SIZE of 35 (ActionSender.java:970-974).
 */
class InventoryTest {

    private static boolean wieldable(int id) {
        return id == 1 || id == 7;
    }

    private static boolean stackable(int id) {
        return id == 10;
    }

    @Test
    void a69ClientIsSentItsOwnItems() {
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.U16, new Generator(InventoryTest::wieldable, InventoryTest::stackable));
        o.send(new Outbound.Inventory(List.of(new Outbound.Shown(1, 0, false, true), new Outbound.Shown(10, 1000, false, false),
                new Outbound.Shown(3, 0, false, false), new Outbound.Shown(7, 0, false, false))));
        String bits = "0000000001" + "1" + "0000001010" + "0000001111101000" + "0000000011" + "0000000111" + "0";
        bits += "0".repeat((8 - bits.length() % 8) % 8);
        StringBuilder payload = new StringBuilder();
        for (int i = 0; i < bits.length(); i += 8) {
            payload.append(String.format("%02x", Integer.parseInt(bits.substring(i, i + 8), 2)));
        }
        int size = 1 + payload.length() / 2;
        assertEquals("0002df23" + String.format("%04x", size) + "fc" + payload, HexFormat.of().formatHex(o.take()));
    }

    @Test
    void anEmptyInventoryHasNoPayload() {
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.U16, new Generator(InventoryTest::wieldable, InventoryTest::stackable));
        o.send(new Outbound.Inventory(List.of()));
        assertEquals("0002df23" + "0001fc", HexFormat.of().formatHex(o.take()));
    }
}
