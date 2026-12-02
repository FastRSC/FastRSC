package fastrsc.server.model.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Reference;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * {@link NpcAppearance} against the reference's {@code PlayerAppearance} impersonating an {@code NPCDef}
 * (PlayerAppearance.java:58-138, :184-238): the hair, top, trouser and skin colours every appearance block writes for a
 * player shown as an NPC (GameStateUpdater.java:994-1005), for random colours and the near-black ones its override takes,
 * the skin within every limit a client of each family gives (4 for the authentic ones, the custom client's own).
 */
@Tag("differential")
class NpcAppearanceDifferentialTest {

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

    @Test
    void every_colour_is_the_references() {
        Random r = new Random(184);
        for (int round = 0; round < 20_000; round++) {
            int[] c = new int[4];
            for (int i = 0; i < 4; i++) {
                c[i] = switch (r.nextInt(4)) {
                    case 0 -> r.nextInt(7) - 1;
                    case 1 -> r.nextInt(0x1000000);
                    case 2 -> 0x303030 + r.nextInt(5) - 2;
                    default -> r.nextInt(256) * 0x10101;
                };
            }
            Object def = ref.bare("com.openrsc.server.external.NPCDef");
            Reference.set(def, "hairColour", c[0]);
            Reference.set(def, "topColour", c[1]);
            Reference.set(def, "bottomColour", c[2]);
            Reference.set(def, "skinColour", c[3]);
            Object appearance = ref.make("com.openrsc.server.model.PlayerAppearance", 2, 8, 14, 0, 1, 2);
            Reference.call(appearance, "setNpcAppearance", def);
            NpcAppearance mine = new NpcAppearance(c[0], c[1], c[2], c[3]);
            String what = "colours " + java.util.Arrays.toString(c);
            assertEquals((int) (byte) Reference.call(appearance, "getHairColour"), mine.shownHair(), what);
            assertEquals((int) (byte) Reference.call(appearance, "getTopColour"), mine.shownTop(), what);
            assertEquals((int) (byte) Reference.call(appearance, "getTrouserColour"), mine.shownTrousers(), what);
            for (int limit : new int[] {0, 4, 5, 20, 42, 43, 100}) {
                assertEquals((int) (byte) Reference.call(appearance, "getSkinColour", limit), mine.shownSkin(limit), what + ", limit " + limit);
            }
        }
    }
}
