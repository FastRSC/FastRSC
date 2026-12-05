package fastrsc.server.player;

import fastrsc.server.rng.Stream;
import java.awt.Font;
import java.awt.image.BufferedImage;
import java.util.List;
import java.util.function.Supplier;

/**
 * How a sleep word becomes a picture: the custom client is sent the picture as a PNG ({@link SleepImage#png}), an
 * authentic client its run-length image ({@link SleepImage#runLength}), as for a prerendered file
 * (CaptchaGenerator.java:90-140). Every draw a picture takes is made by {@link #draw}, on the game thread, in its order;
 * the picture is painted later, on any thread, from those draws alone.
 */
public interface SleepwordStrategy {

    /** Upstream's colourful picture of a generated word ({@code makeColourfulRSCLCaptcha}, CaptchaGenerator.java:337-361). */
    String COLOURFUL = "colourful";
    /** White capitals on black, one bit a pixel, each letter's face, size, slant, weight and place drawn: the authentic look. */
    String PLAIN = "plain";
    /** {@link #PLAIN}'s letters turned and crowded, the word bent along a wave, crossed by lines and speckled. */
    String NOISY = "noisy";

    List<String> NAMES = List.of(COLOURFUL, PLAIN, NOISY);

    String name();

    /**
     * Whether an authentic client's image of the picture shows all of it: white on black. Upstream's conversion keeps
     * only near-white pixels (CaptchaGenerator.java:235), so of a colourful picture it keeps only the white letters.
     */
    boolean monochrome();

    /** Makes every draw one picture of {@code word} takes, on {@code rng} in order; the picture comes from those alone. */
    Supplier<BufferedImage> draw(String word, Stream rng);

    /**
     * The strategy named {@code name}.
     *
     * @param fonts the data root's fonts before sizing, in file-name order, a font that failed to load null
     *     ({@code CaptchaGenerator.loadFonts}, CaptchaGenerator.java:376-386)
     * @param colourfulFonts the fonts {@link #COLOURFUL} draws in at the moment of a draw, sized as upstream sizes them
     *     ({@link Captcha#sized})
     * @throws IllegalArgumentException for a name not in {@link #NAMES}
     */
    static SleepwordStrategy of(String name, Font[] fonts, Supplier<Font[]> colourfulFonts) {
        return switch (name) {
            case COLOURFUL -> new SleepwordStrategies.Colourful(colourfulFonts);
            case PLAIN -> new SleepwordStrategies.Lettering(PLAIN, fonts, false);
            case NOISY -> new SleepwordStrategies.Lettering(NOISY, fonts, true);
            default -> throw new IllegalArgumentException("a sleep word strategy is one of " + NAMES + ", not " + name);
        };
    }
}
