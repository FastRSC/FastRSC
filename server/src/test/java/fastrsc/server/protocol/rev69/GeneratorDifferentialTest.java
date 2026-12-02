package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.GeneratorCases;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.Reference;
import fastrsc.server.protocol.ReferenceGenerator;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * {@link Generator} and the u16 framing of {@link Outbox} against the reference: each record of {@link GeneratorCases}
 * fastrsc sends a 69 client, framed, is byte for byte what {@code Payload69Generator} makes of the struct
 * {@code ActionSender} fills for it, through its {@code RSCProtocolEncoder} (RSCProtocolEncoderMain.java:141-151). The
 * inventory, a deliberate deviation (design §2, U48), is {@link InventoryTest}'s.
 */
@Tag("differential")
class GeneratorDifferentialTest {

    private static final int[] KEYS = {0, 0, 0, 0};

    private static Reference ref;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private static boolean wieldable(int id) {
        return id % 3 == 1;
    }

    private static boolean stackable(int id) {
        return id % 5 == 2 || id == 10;
    }

    private static ReferenceGenerator theirs() {
        return new ReferenceGenerator(ref, Revision.VERSION, KEYS).mineThrough(new Generator(GeneratorDifferentialTest::wieldable,
                GeneratorDifferentialTest::stackable));
    }

    /** Every {@code OpcodeOut} the reference's generator maps, at the wire opcode 69's map gives it. */
    @Test
    void theMappedOpcodesAreTheReferencesMap() {
        Map<?, ?> map = (Map<?, ?>) Reference.get(new ReferenceGenerator(ref, Revision.VERSION, KEYS).generator(), "opcodeMap");
        TreeMap<String, Integer> theirs = new TreeMap<>();
        map.forEach((k, v) -> theirs.put(((Enum<?>) k).name(), (Integer) v));
        TreeMap<String, Integer> mine = new TreeMap<>();
        for (Revision.Out o : Revision.Out.values()) {
            mine.put(o.name(), o.wire);
        }
        assertEquals(theirs, mine);
    }

    @Test
    void everyRecordIsSentAsTheReferenceSendsIt() {
        ReferenceGenerator theirs = theirs();
        List<GeneratorCases.Case> cases = new GeneratorCases(ref, Revision.VERSION).build();
        List<String> failures = new ArrayList<>();
        for (GeneratorCases.Case c : cases) {
            byte[] mine = theirs.mine(c);
            byte[] reference;
            try {
                reference = theirs.theirs(c);
            } catch (Reference.Thrown e) {
                // ActionSender sends nothing on a GameNetworkException and lets anything else through (ActionSender.java:93-111).
                reference = e.getCause().getClass().getSimpleName().equals("GameNetworkException") ? new byte[0] : null;
            }
            if (!Arrays.equals(mine, reference) && failures.size() < 80) {
                failures.add(c.mine().getClass().getSimpleName() + " " + c.opcode() + ": reference " + ReferenceGenerator.hex(reference)
                        + ", fastrsc " + ReferenceGenerator.hex(mine) + " for " + c.mine());
            }
        }
        System.out.printf("69: %d records compared%n", cases.size());
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, listed above");
    }

    /** A run of records through one channel, one take. */
    @Test
    void aTicksFramesFollowInOrder() {
        ReferenceGenerator theirs = theirs();
        Outbox o = ReferenceGenerator.plainOutbox(Revision.VERSION, new Generator(GeneratorDifferentialTest::wieldable,
                GeneratorDifferentialTest::stackable));
        Object channel = theirs.channel();
        ByteArrayOutputStream reference = new ByteArrayOutputStream();
        for (GeneratorCases.Case c : new GeneratorCases(ref, Revision.VERSION).build()) {
            byte[] one;
            try {
                one = theirs.theirs(c);
            } catch (Reference.Thrown e) {
                continue;
            }
            if (theirs.mine(c) == null) {
                continue;
            }
            o.send(c.mine());
            reference.writeBytes(one);
        }
        assertEquals(HexFormat.of().formatHex(reference.toByteArray()), HexFormat.of().formatHex(o.take()));
        assertTrue(channel != null);
    }
}
