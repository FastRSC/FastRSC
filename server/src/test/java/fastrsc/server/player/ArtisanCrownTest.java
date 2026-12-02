package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.view.ViewUpdater;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The crown of the artisan on a Cabbage world (Player.java:1774-1780, :1812-1815; EnchantedCrowns.java:13-34, :85-98,
 * :160-166): worn, an award with fatigue in an artisan skill doubles on a roll of 15 in 99, with a line and a charge; the
 * fifteenth charge shatters the crown. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class ArtisanCrownTest {

    private static final String SHINES = "Your crown shines and you become more experienced";
    private static final String STARTS = "@or1@You start a new crown of the artisan";

    @Test
    void theCrownDoublesSmithingExperienceFifteenTimesAndShatters() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        world.crowns = new Crowns(world, items);
        Experience experience = new Experience(world);
        Player p = wearer(world, items);
        int slot = items.def(Crowns.CROWN_OF_THE_ARTISAN).wornItemIndex();
        int smithing = world.skills.index("Smithing");

        int awards = 1000;
        int[] gained = new int[awards];
        for (int i = 0; i < awards; i++) {
            p.fatigue = 0;
            long before = p.xp[smithing];
            experience.award(p, smithing, 10, true, false);
            gained[i] = (int) (p.xp[smithing] - before);
        }
        int base = java.util.Arrays.stream(gained).min().getAsInt();
        assertTrue(base > 0, "an award is worth something");
        long doubled = java.util.Arrays.stream(gained).filter(g -> g == 2 * base).count();
        long plain = java.util.Arrays.stream(gained).filter(g -> g == base).count();
        assertEquals(15, doubled, "doubled until the crown's last charge");
        assertEquals(awards - 15, plain, "every other award as it is");
        String sent = new String(p.out.take(), StandardCharsets.ISO_8859_1);
        assertEquals(15, count(sent, SHINES), "the line with each doubling");
        assertEquals(1, count(sent, STARTS), "the first charge starts the crown");
        assertEquals(1, count(sent, " shatters"), "the fifteenth shatters it");
        assertNull(p.equipment[slot], "the crown is gone");
        assertFalse(p.cache.containsKey("artisancrown"), "and its count with it");
    }

    @Test
    void aQuestsExperienceAndASkillOutsideTheSixAreNotDoubled() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        world.crowns = new Crowns(world, items);
        Experience experience = new Experience(world);
        Player p = wearer(world, items);
        int smithing = world.skills.index("Smithing");
        int mining = world.skills.index("Mining");
        for (int i = 0; i < 300; i++) {
            p.fatigue = 0;
            experience.award(p, smithing, 10, true, true);
            experience.award(p, smithing, 10, false, false);
            experience.award(p, mining, 10, true, false);
        }
        assertEquals(0, count(new String(p.out.take(), StandardCharsets.ISO_8859_1), SHINES));
        assertFalse(p.cache.containsKey("artisancrown"));
    }

    private static Player wearer(GameWorld world, Items items) {
        Player p = TestWorld.player(world, "smith", 1, 120, 648);
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
        p.equipment[items.def(Crowns.CROWN_OF_THE_ARTISAN).wornItemIndex()] = new Item(Crowns.CROWN_OF_THE_ARTISAN, 1, false, true);
        return p;
    }

    private static int count(String text, String what) {
        int n = 0;
        for (int at = text.indexOf(what); at >= 0; at = text.indexOf(what, at + 1)) {
            n++;
        }
        return n;
    }
}
