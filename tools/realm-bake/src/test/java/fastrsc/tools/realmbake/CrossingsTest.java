package fastrsc.tools.realmbake;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.util.Arrays;
import java.util.List;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.nav.Transport;
import openrsc.nav.transports.AllTransports;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/** The crossings' sidecar of the authentic world, as the bake writes it. */
class CrossingsTest {

    private static ServerData data;
    private static List<Transport> transports;
    private static Crossings.File file;

    @BeforeAll
    static void load() throws Exception {
        ServerConf conf = ServerConf.at(TestInputs.dataRoot().resolve("conf/server"));
        WorldProfile world = WorldProfile.authentic();
        try (LandscapeSource landscape = world.openLandscape(conf)) {
            data = ServerData.load(conf, world, landscape);
        }
        transports = AllTransports.defaultRegistry(data);
        file = Crossings.of(data, transports);
    }

    @Test
    void aTollGateTalksToItsGuardsByIdAndAnswersTheirMenu() {
        Crossings.Crossing toll = file.crossings().get("AL_KHARID_BORDER#tollWest");
        assertNotNull(toll);
        assertTrue(toll.awaits());
        assertFalse(toll.dialog().isEmpty());
        assertTrue(toll.npcIds().length > 0, "the guards by id: the crossing names no spawn");
        assertFalse(toll.cutter());
    }

    @Test
    void anAmuletsRubAnswersItsMenuWithItsDestination() {
        Crossings.Crossing rub = file.crossings().get("DRAGONSTONE_AMULET_EDGEVILLE");
        assertNotNull(rub);
        assertArrayEquals(new String[] {"edgeville"}, rub.dialog().getFirst());
    }

    @Test
    void aWebIsCutWithTheBestCutterCarried() {
        assertTrue(file.crossings().values().stream().anyMatch(Crossings.Crossing::cutter));
        assertEquals(13, file.knife());
        assertFalse(file.meleeWeapons().isEmpty());
        assertFalse(file.meleeWeapons().contains(file.knife()));
    }

    @Test
    void entranasMonkRefusesTheNotesOfTheGearHeRefuses() {
        Crossings.Crossing monk = file.crossings().get("PORT_SARIM_ENTRANA_SHIP_MONK");
        assertNotNull(monk);
        assertEquals(List.of("NOT_CARRYING_COMBAT_GEAR"), monk.refusesNotes());
        int[] banned = file.noteBans().get("NOT_CARRYING_COMBAT_GEAR");
        assertNotNull(banned);
        assertTrue(Arrays.stream(banned).anyMatch(id -> id == ItemId.BRONZE_LONG_SWORD.id()), "a sword's notes");
        assertTrue(Arrays.stream(banned).noneMatch(id -> id == ItemId.COINS.id()), "coins pass");
        assertTrue(
                file.crossings().get("AL_KHARID_BORDER#tollWest").refusesNotes().isEmpty(), "the toll takes notes");
    }

    @Test
    void aCrossingAScriptDrivesIsNotAmongThem() {
        for (Transport t : transports) {
            if (!Crossings.takes(t)) {
                assertNull(file.crossings().get(t.name()), t.name());
            }
        }
        assertTrue(transports.stream().anyMatch(t -> !Crossings.takes(t)), "the world has scripted crossings");
    }

    @Test
    void eachBankStopSaysWhatOpensIt() {
        Crossings.Bank draynor = bank(220, 635);
        assertNull(draynor.chest());
        assertFalse(draynor.quick());
        assertEquals(3, draynor.staff().size());
        assertArrayEquals(new int[] {58, 731}, bank(59, 731).chest());
        assertEquals(
                data.world().rules().quickBank(),
                file.banks().stream().anyMatch(Crossings.Bank::quick),
                "Falador west's bank, which only ::b opens, where ::b is on");
        assertTrue(file.banks().stream().noneMatch(b -> b.x() == 555 && b.z() == 455), "no stop at McGrubor's chest");
    }

    private static Crossings.Bank bank(int x, int z) {
        return file.banks().stream()
                .filter(b -> b.x() == x && b.z() == z)
                .findFirst()
                .orElseThrow(() -> new AssertionError("no bank at " + x + "," + z));
    }
}
