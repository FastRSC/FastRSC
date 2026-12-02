package fastrsc.server.protocol.rev203;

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
import java.util.TreeMap;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * {@link Generator} and the framing of {@link Outbox} for each family from 196 to 203 against the reference: each record of
 * {@link GeneratorCases} fastrsc sends a client of the family, framed and ISAAC-encoded, is byte for byte what the
 * reference's {@code Payload<version>Generator} makes of the struct {@code ActionSender} fills for it, through its
 * {@code RSCProtocolEncoder} on a Netty channel holding the same cipher.
 */
@Tag("differential")
class GeneratorDifferentialTest {

    private static final int[] KEYS = {0x1234_5678, -0x6789_abcd, 0x0bad_f00d, 42};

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

    /** The family's version: 196, 198, 199, 201, 202 or 203. */
    static int version(Revision r) {
        return Integer.parseInt(r.name().substring(1));
    }

    /** Every {@code OpcodeOut} the reference's generator maps, at the wire opcode the family's map gives it. */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void theMappedOpcodesAreTheReferencesMap(Revision r) {
        // 196 to 202 keep the map in a static field "opcodes", 203 in an instance field of that name (Payload203Generator.java:98).
        Map<?, ?> map = (Map<?, ?>) Reference.get(new ReferenceGenerator(ref, version(r), KEYS).generator(), "opcodes");
        TreeMap<String, Integer> theirs = new TreeMap<>();
        map.forEach((k, v) -> theirs.put(((Enum<?>) k).name(), (Integer) v));
        TreeMap<String, Integer> mine = new TreeMap<>();
        for (Revision.Out o : Revision.Out.values()) {
            if (r.wire(o) >= 0) {
                mine.put(o.name(), r.wire(o));
            }
        }
        assertEquals(theirs, mine);
    }

    @ParameterizedTest
    @EnumSource(Revision.class)
    void everyRecordIsSentAsTheReferenceSendsIt(Revision r) {
        ReferenceGenerator theirs = new ReferenceGenerator(ref, version(r), KEYS);
        List<GeneratorCases.Case> cases = new GeneratorCases(ref, version(r)).build();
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
        System.out.printf("%s: %d records compared%n", r, cases.size());
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, listed above");
    }

    /** A run of records through one cipher, one take: the opcodes encoded in the order sent. */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void aTicksFramesShareTheCipherInOrder(Revision r) {
        ReferenceGenerator theirs = new ReferenceGenerator(ref, version(r), KEYS);
        Outbox o = new Outbox();
        o.authentic(new Isaac(KEYS), ClientProfile.Family.of(version(r)));
        Object channel = theirs.channel();
        ByteArrayOutputStream reference = new ByteArrayOutputStream();
        for (GeneratorCases.Case c : new GeneratorCases(ref, version(r)).build()) {
            if (c.parts() != null) {
                continue;
            }
            byte[] one;
            try {
                one = ReferenceGenerator.encode(channel, theirs.generate(c));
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
    }
}
