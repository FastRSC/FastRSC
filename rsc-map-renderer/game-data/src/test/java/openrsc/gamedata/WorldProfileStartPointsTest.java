package openrsc.gamedata;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import openrsc.gamedata.geometry.Point;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class WorldProfileStartPointsTest {

    @TempDir
    Path dir;

    @Test
    void aNewCharacterStartsOnTutorialIslandUnlessItArrivesInLumbridge() throws IOException {
        Path conf = Files.writeString(dir.resolve("w.conf"), "respawn_location_x: 130\nrespawn_location_y: 640\n");
        WorldProfile tutorial = WorldProfile.fromConfFile(conf);
        assertEquals(Point.of(130, 640), tutorial.respawn());
        assertEquals(Point.of(216, 744), tutorial.firstLogin());
        WorldProfile lumbridge = WorldProfile.fromConfFile(conf, Map.of("arrive_lumbridge", "true"));
        assertEquals(Point.of(130, 640), lumbridge.firstLogin());
    }

    @Test
    void anUnsetRespawnIsTheServersDefault() throws IOException {
        Path conf = Files.writeString(dir.resolve("w.conf"), "");
        assertEquals(Point.of(120, 648), WorldProfile.fromConfFile(conf).respawn());
        assertEquals(Point.of(120, 648), WorldProfile.builder("b").build().respawn());
    }
}
