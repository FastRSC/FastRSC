package fastrsc.content.plugins.authentic;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.world.defs.SpellDef;
import fastrsc.world.spawn.NpcLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Plugins that throw on states only a test fixture or staff makes stop where they threw, without the exception, a
 * deliberate deviation (design §2, U76): the magic instructor's stage read unset (MagicInstructor.java:80), {@code arrav_gang} stored as a flag (ShieldOfArrav.java:81,
 * :86), the Mage Arena's {@code kolodion_stage} read unset (MageArena.java:75) and a Kolodion form summoned for no one
 * (:614, :808). On a live Uranium world with its content and the test capability over sockets, each throw logged; runs
 * only with {@code -Dfastrsc.dataRoot}.
 */
class FixtureStatesLiveTest {

    /** {@code NpcId.MAGIC_INSTRUCTOR}. */
    private static final int MAGIC_INSTRUCTOR = 494;
    /** {@code NpcId.ALFONSE_THE_WAITER}. */
    private static final int ALFONSE = 260;
    /** {@code NpcId.KOLODION}, at the arena's entrance. */
    private static final int KOLODION = 712;
    /** {@code NpcId.KOLODION_HUMAN}, the first form. */
    private static final int KOLODION_HUMAN = 713;

    @Test
    void theMagicInstructorWithNoStageEndsWithoutAThrow(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("fixture")) {
            int[] npc = live.besideNpc("fixture", MAGIC_INSTRUCTOR);
            assertNotNull(npc, "the instructor with a free tile beside him");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Now go through the next door"), "his last line");
            live.ticks(4);
            assertFalse(live.log().contains("threw"), live.log());
        }
    }

    @Test
    void aGangStoredAsAFlagReadsAsNoGang(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("fixture")) {
            live.of("fixture", p -> p.cache.put("arrav_gang", Boolean.TRUE));
            int[] npc = live.besideNpc("fixture", ALFONSE);
            assertNotNull(npc, "Alfonse with a free tile beside him");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("No thankyou"), "his menu (AlfonseTheWaiter.java:30-32)");
            assertFalse(live.log().contains("threw"), live.log());
        }
    }

    @Test
    void anUnsetKolodionStageEndsTheReturnWithoutAThrow(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("fixture")) {
            live.of("fixture", p -> {
                p.cache.put("mage_arena", 1);
                return null;
            });
            magic(live, 60);
            int[] npc = live.besideNpc("fixture", KOLODION);
            assertNotNull(npc, "Kolodion with a free tile beside him");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("let us continue with the battle...now"), "his last line");
            // Stage 1's return teleports into the arena before it reads the stage (MageArena.java:71-75).
            ContentLiveWorld.waitFor(() -> List.of(229, 130).equals(live.of("fixture", p -> List.of(p.x, p.y))), "in the arena");
            live.ticks(4);
            assertFalse(live.log().contains("threw"), live.log());
        }
    }

    @Test
    void aKolodionSummonedForNoOneIsNotBlocked(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("fixture")) {
            magic(live, 60);
            int[] at = live.of("fixture", p -> new int[] {p.x, p.y});
            int index = live.call(world -> world.registerNpc(new NpcLoc(KOLODION_HUMAN, at[0] + 1, at[1], at[0] + 1, at[0] + 1,
                    at[1], at[1])).index);
            int spell = live.call(world -> {
                List<SpellDef> spells = world.image.definitions().spells();
                for (int i = 0; i < spells.size(); i++) {
                    if (spells.get(i).name().equalsIgnoreCase("Wind strike")) {
                        var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("fixture"));
                        for (SpellDef.RuneCost r : spells.get(i).requiredRunes()) {
                            p.inventory.add(new fastrsc.server.model.player.Item(r.rune(), r.count(), false, false));
                        }
                        return i;
                    }
                }
                return -1;
            });
            live.ticks(3);
            client.send(50, ByteBuffer.allocate(4).putShort((short) spell).putShort((short) index).array());
            live.ticks(4);
            client.send(190, ByteBuffer.allocate(2).putShort((short) index).array());
            live.ticks(4);
            assertFalse(live.log().contains("threw"), live.log());
        }
    }

    private static ContentLiveWorld boot(Path dir) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("fixture", 10, 120, 648));
    }

    private static void magic(ContentLiveWorld live, int level) throws Exception {
        live.call(world -> {
            var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("fixture"));
            int magic = world.skills.index("Magic");
            p.level[magic] = level;
            p.maxLevel[magic] = level;
            return null;
        });
    }
}
