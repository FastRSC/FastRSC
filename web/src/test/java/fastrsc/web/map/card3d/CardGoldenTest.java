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
 * root's Coleslaw realm with the client's own cache, at several angles, zooms and sizes (the fixture's scene.json), each
 * card compared pixel for pixel with its golden image. Any pixel that differs fails it; the cards drawn are left in
 * build/card3d-golden/ to look at.
 *
 * <p>A change meant to alter the cards draws them again ({@code ./gradlew :web:cardTool --args="cards ROOT
 * rsccoleslaw.conf clients/openrsc/Client_Base/Cache web/src/test/resources/fastrsc/web/map/card3d/fixture/scene.json
 * OUT"}, or this test's build/card3d-golden/), and they replace the golden images once they have been looked at.
 */
class CardGoldenTest {

    static final String CONF = "rsccoleslaw.conf";

    /** The client's own cache, the one its browser build bakes (the build's {@code fastrsc.web.clientCache}). */
    static Path clientCache() {
        return Path.of(Objects.requireNonNull(System.getProperty("fastrsc.web.clientCache"), "fastrsc.web.clientCache"));
    }

    @Test
    void everyCardMatchesItsGoldenImage() throws IOException, URISyntaxException {
        Path fixture = Path.of(Objects.requireNonNull(getClass().getResource("fixture/scene.json")).toURI()).getParent();
        CardScene scene = CardScene.read(fixture.resolve("scene.json"));
        CardRender.Inputs in = Objects.requireNonNull(
                CardRender.Inputs.of(TestInputs.dataRoot(), Path.of(CONF), clientCache()), "the card's inputs");
        Path drawn = Files.createDirectories(Path.of("build/card3d-golden"));
        assertTrue(scene.cards().size() >= 6, "the fixture's cards");
        Map<String, BufferedImage> cards = CardTool.cards(in, in.defs(), scene);
        List<String> failed = new ArrayList<>();
        for (CardScene.Card c : scene.cards()) {
            String name = CardTool.name(c);
            BufferedImage card = cards.get(name);
            ImageIO.write(card, "png", drawn.resolve(name).toFile());
            Path goldenFile = fixture.resolve("golden").resolve(name);
            if (!Files.isRegularFile(goldenFile)) {
                failed.add(name + ": no golden image");
                continue;
            }
            BufferedImage golden = ImageIO.read(goldenFile.toFile());
            assertEquals(c.w() + "x" + c.h(), golden.getWidth() + "x" + golden.getHeight(), name);
            int differ = 0;
            for (int y = 0; y < c.h(); y++) {
                for (int x = 0; x < c.w(); x++) {
                    if ((card.getRGB(x, y) & 0xffffff) != (golden.getRGB(x, y) & 0xffffff)) {
                        differ++;
                    }
                }
            }
            if (differ > 0) {
                failed.add(name + ": " + differ + " px differ");
            }
        }
        assertEquals(List.of(), failed, "cards unlike their golden images (drawn into " + drawn.toAbsolutePath() + ")");
    }
}
