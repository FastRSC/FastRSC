package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.awt.image.BufferedImage;
import java.util.List;
import org.junit.jupiter.api.Test;

class FloorTilesTest {

    @Test
    void levelsHalveUntilTheImageFitsOneTile() {
        assertEquals(1, FloorTiles.levels(FloorTiles.PX, FloorTiles.PX));
        assertEquals(2, FloorTiles.levels(FloorTiles.PX + 1, 10));
        // A walls-lines floor: 6048 by 5664, then 3024, 1512, 756, 378.
        assertEquals(5, FloorTiles.levels(6048, 5664));
    }

    @Test
    void tilesCoverTheLevelFromItsTopLeftTheLastOnesNarrower() {
        List<FloorTiles.Tile> tiles = FloorTiles.tiles(FloorTiles.PX * 2 + 3, FloorTiles.PX);
        assertEquals(3, tiles.size());
        assertEquals(new FloorTiles.Tile(2, 0, FloorTiles.PX * 2, 0, 3, FloorTiles.PX), tiles.get(2));
    }

    @Test
    void halfIsTheAlphaWeightedMeanRoundedUp() {
        BufferedImage img = new BufferedImage(3, 1, BufferedImage.TYPE_INT_ARGB);
        img.setRGB(0, 0, 0xFFFF0000);
        img.setRGB(1, 0, 0x00000000);
        img.setRGB(2, 0, 0x800000FF);
        BufferedImage half = FloorTiles.half(img);
        assertEquals(2, half.getWidth());
        // Red over a clear pixel: still red, half as opaque, never darkened toward the clear pixel's black.
        assertEquals(0x80FF0000, half.getRGB(0, 0));
        assertEquals(0x800000FF, half.getRGB(1, 0));
    }
}
