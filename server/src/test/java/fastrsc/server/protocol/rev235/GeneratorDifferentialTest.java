package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.GeneratorCases;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.Reference;
import fastrsc.server.protocol.ReferenceGenerator;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * {@link Generator} and the 235 framing of {@link Outbox} against the reference: each outbound
 * record of {@link GeneratorCases} fastrsc sends a 235 client, framed and ISAAC-encoded, is byte for byte what the
 * reference's {@code Payload235Generator} makes of the struct {@code ActionSender} fills for it, put through its
 * {@code RSCProtocolEncoder} on a Netty channel holding the same cipher.
 */
@Tag("differential")
class GeneratorDifferentialTest {

    private static final int[] KEYS = {0x1234_5678, -0x6789_abcd, 0x0bad_f00d, 42};

    private static Reference ref;
    private static ReferenceGenerator theirs;
    private static List<GeneratorCases.Case> cases;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
        theirs = new ReferenceGenerator(ref, 235, KEYS);
        cases = new GeneratorCases(ref, 235).build();
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    @Test
    void theMappedOpcodesAreTheReferencesMap() {
        Map<?, ?> map = (Map<?, ?>) Reference.get(ref.bare("com.openrsc.server.net.rsc.generators.impl.Payload235Generator"), "opcodeMap");
        TreeSet<Integer> referenceOps = new TreeSet<>();
        for (Object v : map.values()) {
            referenceOps.add((Integer) v);
        }
        TreeSet<Integer> mine = new TreeSet<>();
        for (int op = 0; op < 256; op++) {
            if (Generator.mapped(op)) {
                mine.add(op);
            }
        }
        assertEquals(referenceOps, mine);
    }

    @Test
    void everyRecordIsSentAsTheReferenceSendsIt() {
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
            if (!Arrays.equals(mine, reference)) {
                failures.add(c.mine().getClass().getSimpleName() + " " + c.opcode() + ": reference " + ReferenceGenerator.hex(reference)
                        + ", fastrsc " + ReferenceGenerator.hex(mine) + " for " + c.mine());
            }
        }
        System.out.printf("%d records compared%n", cases.size());
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, listed above");
    }

    /** A run of records through one cipher, one take: the opcodes encoded in the order sent. */
    @Test
    void aTicksFramesShareTheCipherInOrder() {
        Outbox o = new Outbox();
        o.authentic(new Isaac(KEYS), ClientProfile.Family.R235);
        Object channel = theirs.channel();
        ByteArrayOutputStream reference = new ByteArrayOutputStream();
        for (GeneratorCases.Case c : cases) {
            if (c.parts() != null) {
                continue;
            }
            byte[] one;
            try {
                one = ReferenceGenerator.encode(channel, theirs.generate(c));
            } catch (Reference.Thrown e) {
                continue;
            }
            o.send(c.mine());
            reference.writeBytes(one);
        }
        assertEquals(HexFormat.of().formatHex(reference.toByteArray()), HexFormat.of().formatHex(o.take()));
    }
}
