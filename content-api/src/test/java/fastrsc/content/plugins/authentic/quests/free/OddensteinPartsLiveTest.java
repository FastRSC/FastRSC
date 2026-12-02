package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Oddenstein takes the machine parts as the machine starts, 15 ticks before the ray changes the chicken into Ernest, as
 * Jagex's did, a deliberate deviation (design §2, U216); upstream takes them after the ray (ErnestTheChicken.java:338-351).
 * The chicken is the scene's from then, so a second inventor's machine finds none and its parts are kept; a chicken
 * changed or removed by anything else in those 15 ticks gives the parts back.
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class OddensteinPartsLiveTest {

    /** {@code NpcId.PROFESSOR_ODDENSTEIN}, {@code NpcId.ERNEST_CHICKEN}. */
    private static final int ODDENSTEIN = 38;
    private static final int ERNEST_CHICKEN = 91;
    private static final int RUBBER_TUBE = 213;
    private static final int PRESSURE_GAUGE = 175;
    private static final int OIL_CAN = 208;
    /** {@code Quests.ERNEST_THE_CHICKEN}. */
    private static final int ERNEST_THE_CHICKEN = 6;

    private static ContentLiveWorld boot(Path dir, String... names) throws Exception {
        ContentLiveWorld.Character[] cs = new ContentLiveWorld.Character[names.length];
        for (int i = 0; i < names.length; i++) {
            cs[i] = new ContentLiveWorld.Character(names[i], 10, 120, 648);
        }
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), cs);
    }

    private static void handIn(ContentLiveWorld live, ContentLiveWorld.Client client, String name) throws Exception {
        live.of(name, p -> {
            p.setQuestStage(ERNEST_THE_CHICKEN, 2);
            p.inventory.clear();
            for (int id : new int[] {RUBBER_TUBE, PRESSURE_GAUGE, OIL_CAN}) {
                p.inventory.add(new Item(id, 1, false, false));
            }
            return null;
        });
        int[] npc = live.besideNpc(name, ODDENSTEIN);
        assertNotNull(npc, "Oddenstein with a free tile beside him");
        live.ticks(3);
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
    }

    private static int parts(ContentLiveWorld live, String name) throws Exception {
        return live.of(name, p -> (int) p.inventory.stream()
            .filter(i -> i.id == RUBBER_TUBE || i.id == PRESSURE_GAUGE || i.id == OIL_CAN).count());
    }

    private static int occurrences(String text, String of) {
        int n = 0;
        for (int at = text.indexOf(of); at >= 0; at = text.indexOf(of, at + 1)) {
            n++;
        }
        return n;
    }

    private static int stage(ContentLiveWorld live, String name) throws Exception {
        return live.of(name, p -> p.quests.getOrDefault(ERNEST_THE_CHICKEN, 0));
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Changed {

        @Test
        void aChickenChangedInTheWaitsGivesThePartsBack(@TempDir Path dir) throws Exception {
            try (ContentLiveWorld live = boot(dir, "inventor"); ContentLiveWorld.Client client = live.logIn("inventor")) {
                handIn(live, client, "inventor");
                ContentLiveWorld.waitFor(() -> client.text().contains("Oddenstein starts up the machine"), "the machine's start");
                assertEquals(0, parts(live, "inventor"), "the parts taken as the machine starts");
                // The chicken changed from under the scene, as another player's ray changes it.
                live.content(w -> {
                    w.getNpcById(ERNEST_CHICKEN).remove();
                    return null;
                });
                ContentLiveWorld.waitFor(() -> client.text().contains("Suddenly a ray shoots out of the machine at the chicken"), "the ray");
                ContentLiveWorld.waitFor(() -> parts(live, "inventor") == 3, "the parts back");
                live.ticks(6);
                assertEquals(3, parts(live, "inventor"), "the three parts back");
                assertFalse(client.text().contains("Thank you sir"), "no Ernest");
                assertEquals(2, stage(live, "inventor"), "the quest not completed");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class TwoInventors {

        @Test
        void aSecondInventorFindsTheChickenHeldAndKeepsItsParts(@TempDir Path dir) throws Exception {
            try (ContentLiveWorld live = boot(dir, "first", "second");
                    ContentLiveWorld.Client one = live.logIn("first");
                    ContentLiveWorld.Client two = live.logIn("second")) {
                handIn(live, one, "first");
                ContentLiveWorld.waitFor(() -> one.text().contains("You give a rubber tube"), "the first's hand-over");
                // Oddenstein is the first's only while he speaks: the second asks each tick until he answers and hands its
                // parts in while the first's chicken is still a chicken, held by the first's scene.
                int[] npc = live.besideNpc("second", ODDENSTEIN);
                live.of("second", p -> {
                    p.setQuestStage(ERNEST_THE_CHICKEN, 2);
                    p.inventory.clear();
                    for (int id : new int[] {RUBBER_TUBE, PRESSURE_GAUGE, OIL_CAN}) {
                        p.inventory.add(new Item(id, 1, false, false));
                    }
                    return null;
                });
                for (int i = 0; i < 12 && !two.text().contains("Have you found anything yet?"); i++) {
                    two.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
                    live.ticks(1);
                }
                ContentLiveWorld.waitFor(() -> two.text().contains("Oddenstein starts up the machine"), "the second's machine");
                assertEquals(3, parts(live, "second"), "the second finds no free chicken and keeps its parts");
                ContentLiveWorld.waitFor(() -> one.text().contains("Thank you sir"), "Ernest, for the first");
                assertEquals(0, parts(live, "first"), "the first's parts taken");
                ContentLiveWorld.waitFor(() -> occurrences(two.text(), "Suddenly a ray shoots out of the machine at the chicken") == 1,
                    "the second's ray");
                live.ticks(6);
                assertEquals(3, parts(live, "second"), "the second's parts kept");
                assertEquals(2, stage(live, "second"), "the second's quest not completed");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }
    }
}
