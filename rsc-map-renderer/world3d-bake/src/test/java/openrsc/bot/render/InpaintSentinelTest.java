package openrsc.bot.render;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import java.util.Arrays;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** The seams filled pixel for pixel as eight whole-image passes fill them, whatever the gaps. */
class InpaintSentinelTest {

    private static final int S = WorldRenderer.SENTINEL;

    @Test
    void fillsAsWholeImagePassesDo() {
        Random random = new Random(11);
        for (int t = 0; t < 200; t++) {
            int w = 1 + random.nextInt(60);
            int h = 1 + random.nextInt(40);
            int offset = random.nextInt(3) * w;
            int[] px = new int[offset + w * h + random.nextInt(5)];
            double gaps = random.nextDouble();
            for (int i = 0; i < px.length; i++) {
                px[i] = random.nextDouble() < gaps ? S : random.nextInt(0x1000000);
            }
            if (t % 4 == 0) {
                // A block left undrawn, as beyond the land's edge.
                int bx = random.nextInt(w);
                int by = random.nextInt(h);
                for (int y = by; y < h; y++) {
                    Arrays.fill(px, offset + y * w + bx, offset + y * w + w, S);
                }
            }
            int[] expected = px.clone();
            wholeImagePasses(expected, offset, w, h);
            WorldRenderer.inpaintSentinel(px, offset, w, h);
            assertArrayEquals(expected, px, "image " + t + ", " + w + "x" + h);
        }
    }

    /** Eight passes, each over every pixel of a copy of the image as the pass before left it. */
    private static void wholeImagePasses(int[] px, int offset, int w, int h) {
        for (int pass = 0; pass < 8; pass++) {
            int[] src = Arrays.copyOfRange(px, offset, offset + w * h);
            boolean changed = false;
            for (int y = 0; y < h; y++) {
                for (int x = 0; x < w; x++) {
                    int i = y * w + x;
                    if (src[i] != S) {
                        continue;
                    }
                    int r = 0, g = 0, b = 0, n = 0;
                    for (int dy = -1; dy <= 1; dy++) {
                        for (int dx = -1; dx <= 1; dx++) {
                            int nx = x + dx;
                            int ny = y + dy;
                            if ((dx == 0 && dy == 0)
                                    || nx < 0
                                    || nx >= w
                                    || ny < 0
                                    || ny >= h
                                    || src[ny * w + nx] == S) {
                                continue;
                            }
                            int c = src[ny * w + nx];
                            r += (c >> 16) & 0xFF;
                            g += (c >> 8) & 0xFF;
                            b += c & 0xFF;
                            n++;
                        }
                    }
                    if (n >= 1) {
                        px[offset + i] = ((r / n) << 16) | ((g / n) << 8) | (b / n);
                        changed = true;
                    }
                }
            }
            if (!changed) {
                break;
            }
        }
    }
}
