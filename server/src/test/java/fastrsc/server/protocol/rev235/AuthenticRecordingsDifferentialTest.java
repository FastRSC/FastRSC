package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.BothParsers;
import fastrsc.server.protocol.Reference;
import fastrsc.tools.authentic.Archive;
import fastrsc.tools.authentic.Packet;
import fastrsc.tools.authentic.Replay;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * Real 235 clients' packets, from a sample of the rscplus recordings of Jagex's servers ({@code replays.root},
 * docs/authentic-replays.md), through {@link Parser} and the reference's {@code Payload235Parser} as
 * {@link BothParsers} compares them, on a world with none and with all of the flags the custom parser reads; and
 * each one-byte-length frame's {@link Validity} against the reference's {@code isPossiblyValid}.
 *
 * <p>The recordings hold real players' chat and names: the report is counts by opcode and the names of the fields
 * that differ, never a payload or a value. The archives are only read, by the {@code :authentic-replays} reader.
 * {@code server.replays} sets how many recordings, spread evenly over the archives (default 200).
 */
@Tag("differential")
class AuthenticRecordingsDifferentialTest {

    private static Reference ref;
    private static BothParsers both;
    private static RsaKeys keys;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        Path root = Path.of(System.getProperty("replays.root", ""));
        Assumptions.assumeTrue(Files.isDirectory(root), "no replays.root");
        ref = new Reference(Reference.jar());
        both = new BothParsers(ref);
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        keys = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        both.keys(keys);
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    /** Per opcode: packets, equal, unreadable by both, different; and the different ones' field names. */
    private static final class Tally {
        long packets;
        long equal;
        long threw;
        long different;
        final Map<String, Long> fields = new TreeMap<>();
    }

    @Test
    void recordedClientPacketsReadAsTheReferenceReadsThem() throws Exception {
        Path root = Path.of(System.getProperty("replays.root"));
        int wanted = Integer.parseInt(System.getProperty("server.replays", "200"));
        List<Archive.Entry> all = Archive.unique(Archive.entries(root));
        List<Archive.Entry> sample = new ArrayList<>();
        for (int i = 0; i < wanted && i < all.size(); i++) {
            sample.add(all.get((int) ((long) i * all.size() / Math.min(wanted, all.size()))));
        }
        BothParsers.Context[] contexts = {new BothParsers.Context(true, false, false, false, false, keys),
            new BothParsers.Context(true, false, true, true, true, keys)};
        Object[] players = {both.player(contexts[0]), both.player(contexts[1])};
        Map<Integer, Tally> tallies = new TreeMap<>();
        Map<Integer, String> names = new TreeMap<>();
        long[] validity = new long[2];
        int[] replays = new int[3];
        Archive.each(sample, 2, res -> {
            if (res.replay() == null) {
                replays[1]++;
                return;
            }
            Replay r = res.replay();
            if (r.revision != 235 || r.client.isEmpty()) {
                replays[2]++;
                return;
            }
            replays[0]++;
            for (Packet p : r.client) {
                if (p.connect() || p.scrubbed()) {
                    continue;
                }
                Tally t = tallies.computeIfAbsent(p.opcode(), k -> new Tally());
                names.putIfAbsent(p.opcode(), p.name());
                for (int i = 0; i < 2; i++) {
                    BothParsers.Outcome o = both.compare(BothParsers.Family.REV235, p.opcode(), p.payload(), players[i], contexts[i]);
                    t.packets++;
                    switch (o.kind()) {
                        case EQUAL -> t.equal++;
                        case BOTH_THREW -> t.threw++;
                        case DIFFERENT -> {
                            t.different++;
                            t.fields.merge(o.named(), 1L, Long::sum);
                        }
                    }
                }
                int length = p.payload().length + 1;
                if (length < 160) {
                    boolean theirs = (boolean) ref.callStatic("com.openrsc.server.net.rsc.parsers.impl.Payload235Parser", "isPossiblyValid", p.opcode(),
                            length, 235)
                            || (boolean) ref.callStatic("com.openrsc.server.net.rsc.parsers.impl.Payload235Parser", "isPossiblyValid", p.opcode(),
                                    length, 175);
                    validity[theirs == Validity.possiblyValid(p.opcode(), length) ? 0 : 1]++;
                }
            }
        });
        System.out.printf("%d recordings read of %d sampled (%d unreadable, %d not 235 or without a client stream)%n", replays[0],
                sample.size(), replays[1], replays[2]);
        System.out.printf("%-6s %-28s %10s %10s %10s %10s%n", "opcode", "name", "readings", "equal", "both threw", "different");
        long different = 0;
        long packets = 0;
        for (Map.Entry<Integer, Tally> e : tallies.entrySet()) {
            Tally t = e.getValue();
            packets += t.packets;
            different += t.different;
            System.out.printf("%-6d %-28s %10d %10d %10d %10d%n", e.getKey(), names.get(e.getKey()), t.packets, t.equal, t.threw, t.different);
            t.fields.forEach((f, n) -> System.out.printf("         %d: %s%n", n, f));
        }
        System.out.printf("%d readings (each packet under two flag sets), %d different; validity agreed on %d frames, differed on %d%n",
                packets, different, validity[0], validity[1]);
        assertTrue(replays[0] > 0, "no recordings read");
        assertTrue(different == 0 && validity[1] == 0, "differences, counted above");
    }
}
