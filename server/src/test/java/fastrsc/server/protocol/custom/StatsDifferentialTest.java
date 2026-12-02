package fastrsc.server.protocol.custom;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.GeneratorCases;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.Reference;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The custom {@link Generator}'s SEND_STATS against {@code PayloadCustomGenerator} (PayloadCustomGenerator.java:212-294):
 * the opcode and payload of each of {@link GeneratorCases}' stats records, the prayer and magic edges among them, and of
 * the same with runecraft and harvesting, which the generator writes after the authentic eighteen where the world has
 * them (:234-239). The custom framing is the outbox's, tested by the custom corpora.
 */
@Tag("differential")
class StatsDifferentialTest {

    private static final String[] SKILLS = {"Attack", "Defense", "Strength", "Hits", "Ranged", "Prayer", "Magic", "Cooking", "Woodcutting",
        "Fletching", "Fishing", "Firemaking", "Crafting", "Smithing", "Mining", "Herblaw", "Agility", "Thieving", "Runecrafting",
        "Harvesting"};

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

    /** The reference's opcode and payload for the struct a case fills, its player a custom client's on a world with or without the two skills. */
    private static String theirs(GeneratorCases.Case c, boolean extraSkills) {
        Object player = ref.player(true, false, false, false);
        Reference.set(player, "clientVersion", 10010);
        Object config = Reference.get(Reference.get(Reference.get(player, "world"), "server"), "config");
        Reference.set(config, "WANT_RUNECRAFT", extraSkills);
        Reference.set(config, "WANT_HARVESTING", extraSkills);
        Object s = ref.make(c.struct());
        c.fill().accept(s);
        Reference.call(s, "setOpcode", ref.enumValue("com.openrsc.server.net.rsc.enums.OpcodeOut", "SEND_STATS"));
        Object packet = Reference.call(ref.make("com.openrsc.server.net.rsc.generators.impl.PayloadCustomGenerator"), "generate", s, player);
        return Reference.call(packet, "getID") + " " + HexFormat.of().formatHex(Reference.readable(Reference.call(packet, "getBuffer")));
    }

    /** fastrsc's opcode and payload, past the custom frame's two length bytes. */
    private static String mine(Outbound p) {
        Outbox o = new Outbox();
        o.send(p);
        byte[] b = o.take();
        return (b[2] & 0xFF) + " " + HexFormat.of().formatHex(Arrays.copyOfRange(b, 3, b.length));
    }

    @Test
    void theStatsAreTheReferences() {
        List<String> failures = new ArrayList<>();
        int compared = 0;
        for (GeneratorCases.Case c : new GeneratorCases(ref, 235).build()) {
            if (!(c.mine() instanceof Outbound.Stats s)) {
                continue;
            }
            compared++;
            String a = theirs(c, false);
            String b = mine(s);
            if (!a.equals(b)) {
                failures.add(s + ": reference " + a + ", fastrsc " + b);
            }
            // The same levels with runecraft and harvesting after them, below 1 where the getters' edges are.
            int[] current = Arrays.copyOf(s.current(), 20);
            int[] max = Arrays.copyOf(s.max(), 20);
            long[] xp = Arrays.copyOf(s.xp(), 20);
            current[18] = s.current()[5];
            current[19] = s.current()[6];
            max[18] = 1;
            max[19] = 99;
            xp[18] = 4;
            xp[19] = -1;
            Outbound.Stats more = new Outbound.Stats(current, max, xp, s.questPoints(), s.prayDrain(), s.influence());
            GeneratorCases.Case twenty = new GeneratorCases.Case(more, "SEND_STATS", c.struct(), o -> {
                c.fill().accept(o);
                for (int i = 18; i < 20; i++) {
                    Reference.set(o, "current" + SKILLS[i], current[i]);
                    Reference.set(o, "max" + SKILLS[i], max[i]);
                    Reference.set(o, "experience" + SKILLS[i], (int) xp[i]);
                }
            }, null);
            a = theirs(twenty, true);
            b = mine(more);
            if (!a.equals(b)) {
                failures.add("with runecraft and harvesting " + s + ": reference " + a + ", fastrsc " + b);
            }
        }
        System.out.printf("custom: %d stats records compared, each with and without runecraft and harvesting%n", compared);
        failures.stream().limit(20).forEach(System.out::println);
        assertTrue(compared > 90 && failures.isEmpty(), failures.size() + " differences, the first above");
    }
}
