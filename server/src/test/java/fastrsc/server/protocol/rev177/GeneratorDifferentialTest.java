package fastrsc.server.protocol.rev177;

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
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * {@link Generator} and the clear framing of {@link Outbox} for 115, 140 and 177 against the reference: each record of
 * {@link GeneratorCases} fastrsc sends a client of the family, framed, is byte for byte what the reference's
 * {@code Payload<version>Generator} makes of the struct {@code ActionSender} fills for it, through its
 * {@code RSCProtocolEncoder} on a Netty channel of that client version (RSCProtocolEncoderMain.java:101-140).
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

    /** Every {@code OpcodeOut} the reference's generator maps, at the wire opcode the family's map gives it. */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void theMappedOpcodesAreTheReferencesMap(Revision r) {
        Map<?, ?> map = (Map<?, ?>) Reference.get(new ReferenceGenerator(ref, r.version(), KEYS).generator(), "opcodeMap");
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
        ReferenceGenerator theirs = new ReferenceGenerator(ref, r.version(), KEYS);
        limitations(theirs, r);
        List<GeneratorCases.Case> cases = new GeneratorCases(ref, r.version()).build();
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

    /** The reference player's {@code ClientLimitations} for the version, which 140's inventory reads (Payload140Generator.java:432). */
    static void limitations(ReferenceGenerator theirs, Revision r) {
        Object limits = ref.bare("com.openrsc.server.net.rsc.ClientLimitations");
        Reference.call(limits, "setKnownLimitations", r.version());
        Reference.set(theirs.player(), "clientLimitations", limits);
    }

    /** A run of records through one channel, one take. */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void aTicksFramesFollowInOrder(Revision r) {
        ReferenceGenerator theirs = new ReferenceGenerator(ref, r.version(), KEYS);
        limitations(theirs, r);
        Outbox o = ReferenceGenerator.outbox(r.version(), KEYS);
        Object channel = theirs.channel();
        ByteArrayOutputStream reference = new ByteArrayOutputStream();
        for (GeneratorCases.Case c : new GeneratorCases(ref, r.version()).build()) {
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
