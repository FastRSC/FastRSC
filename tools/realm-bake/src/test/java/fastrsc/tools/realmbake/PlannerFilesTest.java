package fastrsc.tools.realmbake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.gamedata.landscape.RawSector;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The hosted planner's files: the overlay the walker's tools read, and the tools run over a walker file. */
class PlannerFilesTest {

    @TempDir
    Path dir;

    /** A landscape of one sector, floor 1's north-west, each tile's overlay its place in the sector. */
    private static final LandscapeSource ONE = new LandscapeSource() {
        @Override
        public RawSector sector(int floor, int sectionX, int sectionY) {
            if (floor != 1 || sectionX != 48 || sectionY != 37) {
                return null;
            }
            RawSector s = new RawSector();
            for (int i = 0; i < RawSector.SIZE; i++) {
                s.groundOverlay[i] = (byte) (i % 200);
            }
            return s;
        }

        @Override
        public boolean exists(int floor, int sectionX, int sectionY) {
            return sector(floor, sectionX, sectionY) != null;
        }

        @Override
        public String describe() {
            return "one sector";
        }

        @Override
        public void close() {}
    };

    @Test
    void theOverlayIsATilesByteRowByRowTheFloorsStackedAMissingSectors255() {
        byte[] o = PlannerFiles.overlay(ONE);
        assertEquals(1008 * 944 * 4, o.length);
        assertEquals((byte) 255, o[0], "floor 0 has no sector");
        int floor1 = 944 * 1008;
        assertEquals(0, o[floor1], "the sector's tile (0, 0)");
        assertEquals(1, o[floor1 + 1008], "its tile (0, 1): x-major in the sector, a row down on the map");
        assertEquals(48, o[floor1 + 1], "its tile (1, 0)");
        assertEquals((byte) ((47 * 48 + 47) % 200), o[floor1 + 47 * 1008 + 47]);
        assertEquals((byte) 255, o[floor1 + 48], "the sector east of it");
    }

    private Path tool(Path tools, String name, String script) throws IOException {
        Path t = Files.writeString(tools.resolve(name), "#!/bin/sh\n" + script + "\n");
        Files.setPosixFilePermissions(t, PosixFilePermissions.fromString("rwxr-xr-x"));
        return t;
    }

    @Test
    void theToolsAreRunOverTheWalkerFileAndTheirFilesTaken() throws Exception {
        Path tools = Files.createDirectories(dir.resolve("tools"));
        // A stand-in for the walker's `table labfiles <walk> <overlay> <sites> <out>`.
        tool(tools, "table", "for p in cut edges lbl paid sites sitelist; do cat \"$2\" \"$3\" \"$4\" > \"$5.$p\"; done");
        Path walk = Files.writeString(dir.resolve("realm.walk"), "walk");
        Path scratch = Files.createDirectories(dir.resolve("scratch"));

        Map<String, Path> files = PlannerFiles.make(tools, walk, new byte[] {'o', 'v'}, new byte[] {'s'}, scratch);

        assertEquals(List.of("cut", "edges", "lbl", "paid", "sites", "sitelist"), List.copyOf(files.keySet()));
        assertEquals("walkovs", Files.readString(files.get("lbl")));
        assertEquals("api/nav/radium.paid", PlannerFiles.path("radium", "paid"));
    }

    @Test
    void filesMadeBeforehandAreTakenOnlyOfTheSameInputs() throws Exception {
        Path walk = Files.writeString(dir.resolve("realm.walk"), "walk");
        Path given = Files.createDirectories(dir.resolve("given"));
        for (String part : PlannerFiles.HOSTED) {
            Files.writeString(given.resolve("radium." + part), part);
        }
        Files.writeString(given.resolve("radium.in-walk"), "walk");
        Files.write(given.resolve("radium.in-overlay"), new byte[] {'o'});
        Files.write(given.resolve("radium.in-sites"), new byte[] {'s'});

        byte[] o = {'o'};
        byte[] s = {'s'};
        Map<String, Path> files = PlannerFiles.given(given, "radium", walk, o, s);
        assertEquals(PlannerFiles.HOSTED, List.copyOf(files.keySet()));
        assertEquals("lbl", Files.readString(files.get("lbl")));

        assertNull(PlannerFiles.given(given, "kimchi", walk, o, s), "another realm's");
        assertNull(PlannerFiles.given(given, "radium", walk, new byte[] {'x'}, s), "another overlay");
        assertNull(PlannerFiles.given(given, "radium", walk, o, new byte[] {'x'}), "other sites");
        Files.writeString(walk, "another walk");
        assertNull(PlannerFiles.given(given, "radium", walk, o, s), "another walk");
        Files.writeString(walk, "walk");
        Files.delete(given.resolve("radium.paid"));
        assertNull(PlannerFiles.given(given, "radium", walk, o, s), "a file missing");
    }

    @Test
    void aSiteIsADefsWhoseFirstCommandIsNotWalkToOrWhoseSecondIsNotExamine() {
        assertTrue(PlannerFiles.acts("Open", "Examine"), "a door shut");
        assertTrue(PlannerFiles.acts("WalkTo", "Close"), "a doorframe");
        assertTrue(PlannerFiles.acts("Chop", ""), "a tree");
        assertFalse(PlannerFiles.acts("WalkTo", "Examine"), "a plain wall");
        assertFalse(PlannerFiles.acts("walkto", "examine"), "the commands' case aside");
        assertFalse(PlannerFiles.acts(null, " "), "no commands");
    }

    @Test
    void aToolThatFailsOrIsMissingFailsTheBakeWithWhatItSaid() throws Exception {
        Path tools = Files.createDirectories(dir.resolve("tools"));
        Path walk = Files.writeString(dir.resolve("realm.walk"), "walk");
        Path scratch = Files.createDirectories(dir.resolve("scratch"));
        IOException none = assertThrows(IOException.class, () -> PlannerFiles.make(tools, walk, new byte[1], new byte[0], scratch));
        assertTrue(none.getMessage().startsWith("no walker tool "), none.getMessage());

        tool(tools, "table", "echo 'not this walker file'; exit 3");
        IOException failed =
                assertThrows(IOException.class, () -> PlannerFiles.make(tools, walk, new byte[1], new byte[0], scratch));
        assertEquals("table labfiles failed (3): not this walker file", failed.getMessage());
    }
}
