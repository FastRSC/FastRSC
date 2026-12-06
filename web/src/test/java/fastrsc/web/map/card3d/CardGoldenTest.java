package fastrsc.web.map.card3d;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;

/**
 * The cards draw a fixed crowd exactly as they did: a live crowd of players, NPCs and ground items on the test data
 * root's Coleslaw realm with the client's own cache, at several angles, zooms and sizes (the fixture's scene.json), the
 * building the crowd stands in open and the others roofed; the first two of them on its Uranium realm, whose client
 * draws from the authentic sprites; a door opened and a fire lit on the Coleslaw realm (scenery.json); and players and
 * NPCs walking between tiles in their walk-cycle frames, fighting in their combat frames, under a line, an action bubble,
 * hits bars and hit splats (motion.json), the first card of them on the Uranium realm too; and players' skulls,
 * projectiles in flight between players and NPCs and teleport bubbles (events.json), the first card of them on the
 * Uranium realm too. Each card is compared pixel for pixel with its golden image (golden/, golden/uranium/,
 * golden/scenery/, golden/motion/, golden/motion/uranium/, golden/events/ and golden/events/uranium/).
 * Any pixel that differs fails it; the cards drawn are left in build/card3d-golden/ to look at.
 *
 * <p>A change meant to alter the cards draws them again ({@code ./gradlew :web:cardTool --args="cards ROOT CONF
 * clients/openrsc/Client_Base/Cache web/src/test/resources/fastrsc/web/map/card3d/fixture/scene.json OUT"}, or this
 * test's build/card3d-golden/), and they replace the golden images once they have been looked at.
 */
class CardGoldenTest {

    static final String CONF = "rsccoleslaw.conf";
    /** The authentic realm's conf: no custom sprites. */
    static final String AUTHENTIC_CONF = "uranium.conf";

    /** The client's own cache, the one its browser build bakes (the build's {@code fastrsc.web.clientCache}). */
    static Path clientCache() {
        return Path.of(Objects.requireNonNull(System.getProperty("fastrsc.web.clientCache"), "fastrsc.web.clientCache"));
    }

    @Test
    void everyCardMatchesItsGoldenImage() throws IOException, URISyntaxException {
        CardScene scene = CardScene.read(fixture().resolve("scene.json"));
        assertTrue(scene.cards().size() >= 6, "the fixture's cards");
        assertEquals(List.of(), unlike(CONF, scene, "golden", ""), "cards unlike their golden images (drawn into "
                + Path.of("build/card3d-golden").toAbsolutePath() + ")");
    }

    @Test
    void anAuthenticRealmsCardsMatchTheirGoldenImages() throws IOException, URISyntaxException {
        CardScene all = CardScene.read(fixture().resolve("scene.json"));
        CardScene scene = all.withCards(all.cards().subList(0, 2));
        assertEquals(List.of(), unlike(AUTHENTIC_CONF, scene, "golden/uranium", "uranium-"),
                "cards unlike their golden images (drawn into " + Path.of("build/card3d-golden").toAbsolutePath() + ")");
    }

    @Test
    void aCardDrawsTheWorldsSceneryAsItStandsNow() throws IOException, URISyntaxException {
        CardScene scene = CardScene.read(fixture().resolve("scenery.json"));
        assertEquals(2, scene.scenery().size(), "a door opened and a fire lit");
        assertEquals(List.of(), unlike(CONF, scene, "golden/scenery", "scenery-"),
                "cards unlike their golden images (drawn into " + Path.of("build/card3d-golden").toAbsolutePath() + ")");
    }

    @Test
    void aCardDrawsMobsWalkingAndFightingAndWhatIsOverThem() throws IOException, URISyntaxException {
        CardScene scene = CardScene.read(fixture().resolve("motion.json"));
        assertEquals(List.of(), unlike(CONF, scene, "golden/motion", "motion-"),
                "cards unlike their golden images (drawn into " + Path.of("build/card3d-golden").toAbsolutePath() + ")");
        CardScene first = scene.withCards(scene.cards().subList(0, 1));
        assertEquals(List.of(), unlike(AUTHENTIC_CONF, first, "golden/motion/uranium", "motion-uranium-"),
                "cards unlike their golden images (drawn into " + Path.of("build/card3d-golden").toAbsolutePath() + ")");
    }

    @Test
    void aCardDrawsSkullsProjectilesAndTeleportBubbles() throws IOException, URISyntaxException {
        CardScene scene = CardScene.read(fixture().resolve("events.json"));
        assertEquals(3, scene.shots().size(), "an arrow at an NPC, a spell back and a spell at a player");
        assertEquals(2, scene.bubbles().size(), "a teleport and a telegrab");
        assertEquals(List.of(), unlike(CONF, scene, "golden/events", "events-"),
                "cards unlike their golden images (drawn into " + Path.of("build/card3d-golden").toAbsolutePath() + ")");
        assertEquals(List.of(), unlike(AUTHENTIC_CONF, scene.withCards(scene.cards().subList(0, 1)),
                "golden/events/uranium", "events-uranium-"),
                "cards unlike their golden images (drawn into " + Path.of("build/card3d-golden").toAbsolutePath() + ")");
    }

    private Path fixture() throws URISyntaxException {
        return Path.of(Objects.requireNonNull(getClass().getResource("fixture/scene.json")).toURI()).getParent();
    }

    /** The cards of {@code scene} on realm {@code conf} that differ from their golden images in {@code golden}. */
    private List<String> unlike(String conf, CardScene scene, String golden, String drawnPrefix)
            throws IOException, URISyntaxException {
        CardRender.Inputs in = Objects.requireNonNull(
                CardRender.Inputs.of(TestInputs.dataRoot(), Path.of(conf), clientCache()), "the card's inputs");
        Path drawn = Files.createDirectories(Path.of("build/card3d-golden"));
        Map<String, BufferedImage> cards = CardTool.cards(in, in.defs(), scene);
        List<String> failed = new ArrayList<>();
        for (CardScene.Card c : scene.cards()) {
            String name = CardTool.name(c);
            BufferedImage card = cards.get(name);
            ImageIO.write(card, "png", drawn.resolve(drawnPrefix + name).toFile());
            Path goldenFile = fixture().resolve(golden).resolve(name);
            if (!Files.isRegularFile(goldenFile)) {
                failed.add(golden + "/" + name + ": no golden image");
                continue;
            }
            BufferedImage image = ImageIO.read(goldenFile.toFile());
            assertEquals(c.w() + "x" + c.h(), image.getWidth() + "x" + image.getHeight(), name);
            int differ = 0;
            for (int y = 0; y < c.h(); y++) {
                for (int x = 0; x < c.w(); x++) {
                    if ((card.getRGB(x, y) & 0xffffff) != (image.getRGB(x, y) & 0xffffff)) {
                        differ++;
                    }
                }
            }
            if (differ > 0) {
                failed.add(golden + "/" + name + ": " + differ + " px differ");
            }
        }
        return failed;
    }
}
