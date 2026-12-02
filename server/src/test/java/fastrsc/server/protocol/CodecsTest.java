package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * {@code Codecs.generator}: no 69 generator is had without the item definitions its inventory is made of
 * (Payload69Generator.java:239-251), so none can fail at its first inventory.
 */
class CodecsTest {

    @Test
    void a69GeneratorIsHadOnlyWithItsWorld() {
        assertThrows(NullPointerException.class, () -> Codecs.generator(ClientProfile.Family.R69, null));
        assertThrows(NullPointerException.class, () -> new fastrsc.server.protocol.rev69.Generator(null, id -> false));
        assertThrows(NullPointerException.class, () -> new fastrsc.server.protocol.rev69.Generator(id -> false, null));
    }

    @Test
    void everyOtherFamilysGeneratorReadsNoWorld() {
        for (ClientProfile.Family family : ClientProfile.Family.values()) {
            if (family != ClientProfile.Family.R69) {
                assertNotNull(Codecs.generator(family, null), family.name());
            }
        }
    }

    /** {@code Outbox.authentic} picks the family's generator with no world, which only an ISAAC family's may be. */
    @Test
    void onlyAnIsaacFamilyIsFramedAuthentic() {
        for (ClientProfile.Family family : ClientProfile.Family.values()) {
            Outbox o = new Outbox();
            Isaac cipher = new Isaac(new int[] {0, 0, 0, 0});
            if (Codecs.framing(family) == Codecs.Framing.ISAAC) {
                o.authentic(cipher, family);
            } else {
                assertThrows(IllegalArgumentException.class, () -> o.authentic(cipher, family), family.name());
            }
        }
    }

    /** 38 shares 69's writes but its inventory, which it writes itself, by no item definitions (Payload38Generator.java:227-235). */
    @Test
    void the38InventoryNeedsNoItemDefinitions() {
        Outbound.Inventory inventory = new Outbound.Inventory(List.of(new Outbound.Shown(1, 0, false, true)));
        Outbox o = new Outbox();
        o.plain(Codecs.framing(ClientProfile.Family.R38), Codecs.generator(ClientProfile.Family.R38, null));
        o.send(inventory);
        assertTrue(o.take().length > 0);
        assertThrows(IllegalArgumentException.class,
                () -> fastrsc.server.protocol.rev69.Generator.writeShared(inventory, new Outbox()));
    }
}
