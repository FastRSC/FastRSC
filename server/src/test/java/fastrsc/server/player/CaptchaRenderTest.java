package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;

/**
 * A generated word's PNG, from a render thread that keeps its image and encoder, against the same drawing on a
 * fresh image written by {@code ImageIO.write}: the same bytes, for every word, on threads drawing one after another, in
 * the JDK's own fonts at the sizes the captcha's font takes.
 */
class CaptchaRenderTest {

    /** The colours a generated word's letters are drawn in (CaptchaGenerator.java:37-47), as Captcha keeps them. */
    private static final Color[] COLOURS = Captcha.colours();

    @Test
    void a_kept_renderers_png_is_image_io_writes() throws Exception {
        System.setProperty("java.awt.headless", "true");
        Font[] fonts = {new Font(Font.SERIF, Font.PLAIN, 25), new Font(Font.SANS_SERIF, Font.BOLD, 30),
            new Font(Font.MONOSPACED, Font.PLAIN, 35)};
        String[] words = {"asleep", "fruitcake", "w", "mmmmmmmmmmmm", "bandicoot", "Zz", "quizzical"};
        ExecutorService threads = Executors.newFixedThreadPool(3);
        try {
            List<Future<Integer>> runs = new ArrayList<>();
            for (int t = 0; t < 3; t++) {
                int seed = t;
                runs.add(threads.submit(() -> {
                    var rng = fastrsc.server.rng.Streams.seeded(seed).stream("captcha-render-test", 0);
                    for (int n = 0; n < 150; n++) {
                        Captcha.Drawing d = Captcha.draw(words[n % words.length], rng, fonts.length);
                        assertArrayEquals(fresh(fonts, d), Captcha.render(fonts, d), d.word() + ", draw " + n);
                    }
                    return 150;
                }));
            }
            int done = 0;
            for (Future<Integer> f : runs) {
                done += f.get();
            }
            assertEquals(450, done);
        } finally {
            threads.shutdownNow();
        }
    }

    /** The drawing {@code render} makes, on a fresh image written by {@code ImageIO.write}. */
    private static byte[] fresh(Font[] fonts, Captcha.Drawing d) throws Exception {
        BufferedImage image = new BufferedImage(255 - 10, 40, BufferedImage.TYPE_INT_RGB);
        Graphics2D gfx = image.createGraphics();
        try {
            gfx.setColor(Color.BLACK);
            gfx.fillRect(0, 0, 255, 40);
            int currentX = 10;
            for (int i = 0; i < d.word().length(); i++) {
                gfx.setColor(COLOURS[d.colour()[i]]);
                gfx.setFont(fonts[d.font()[i]]);
                gfx.drawString(String.valueOf(d.word().charAt(i)), currentX, d.baseline()[i]);
                currentX += gfx.getFontMetrics().charWidth(d.word().charAt(i)) + d.gap()[i];
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            ImageIO.setUseCache(false);
            ImageIO.write(image, "PNG", out);
            return out.toByteArray();
        } finally {
            gfx.dispose();
            image.flush();
        }
    }
}
