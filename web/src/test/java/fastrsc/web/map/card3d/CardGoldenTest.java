package fastrsc.web.map.card3d;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;

/**
 * The compositor draws a fixed crowd exactly as it did: a live crowd of players, NPCs and ground items, the parts of a
 * real card bake and of the real sprite atlases it reads, at several angles, zooms and sizes (the fixture's scene.json),
 * each card compared pixel for pixel with its golden image. Any pixel that differs fails it; the cards drawn are left in
 * build/card3d-golden/ to look at.
 *
 * <p>A change meant to alter the cards remakes the fixture, from a card bake and its map bake's {@code api/world3d}
 * (tools/realm3d/README.md):
 * {@code ./gradlew :web:cardTool --args="fixture BAKE WORLD3D web/src/test/resources/fastrsc/web/map/card3d/fixture/scene.json /tmp/fx"},
 * then the golden images from /tmp/fx replace the fixture's once they have been looked at.
 */
class CardGoldenTest {

    @Test
    void everyCardMatchesItsGoldenImage() throws IOException, URISyntaxException {
        Path fixture = Path.of(Objects.requireNonNull(getClass().getResource("fixture/scene.json")).toURI()).getParent();
        CardScene scene = CardScene.read(fixture.resolve("scene.json"));
        CardCamera at = Objects.requireNonNull(scene.camera());
        CardBake bake = new CardBake(fixture.resolve("bake"), 64);
        CardComposer composer = new CardComposer(bake, new CardSprites(fixture.resolve("world3d")));
        Path drawn = Files.createDirectories(Path.of("build/card3d-golden"));
        assertTrue(scene.cards().size() >= 6, "the fixture's cards");
        List<String> failed = new ArrayList<>();
        for (CardScene.Card c : scene.cards()) {
            CardAngle angle = bake.angles().stream().filter(a -> a.id().equals(c.angle())).findFirst().orElseThrow();
            CardCamera cam = new CardCamera(at.x(), at.z(), scene.floor(), at.y(), c.zoom() > 0 ? c.zoom() : at.zoom());
            BufferedImage card = composer.compose(cam, angle, scene.mobs(), c.w(), c.h(), null);
            String name = CardTool.name(c);
            ImageIO.write(card, "png", drawn.resolve(name).toFile());
            BufferedImage golden = ImageIO.read(fixture.resolve("golden").resolve(name).toFile());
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
