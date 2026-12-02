package fastrsc.server.player;

import fastrsc.server.rng.Stream;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.font.FontRenderContext;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Supplier;

/** The {@link SleepwordStrategy} strategies. */
final class SleepwordStrategies {

    private SleepwordStrategies() {}

    /** Upstream's colourful picture: {@link Captcha#draw}'s draws, painted by {@link Captcha#paint}. */
    record Colourful(Supplier<Font[]> fonts) implements SleepwordStrategy {

        @Override
        public String name() {
            return SleepwordStrategy.COLOURFUL;
        }

        @Override
        public boolean monochrome() {
            return false;
        }

        @Override
        public Supplier<BufferedImage> draw(String word, Stream rng) {
            Font[] f = fonts.get();
            Captcha.Drawing d = Captcha.draw(word, rng, f.length);
            return () -> Captcha.picture(f, d);
        }
    }

    /**
     * Capitals in white on black, one bit a pixel and never smoothed, as the original game's sleep words were (the
     * archive's pictures): per letter a face of the data root's fonts, a size, a slant, a weight, a lift and the gap after
     * it; with {@code noise}, each letter also turned, the gaps closer, the word bent along a wave, two lines across it,
     * white specks around it and black ones in it. A word wider than the image is squeezed to fit; the last column stays
     * black, as the authentic client draws it only when it is one colour (CaptchaGenerator.java:298-313).
     */
    static final class Lettering implements SleepwordStrategy {

        /** The widest a word is drawn before it is squeezed; the strip it is set on first. */
        private static final int STRIP = 1024;
        private static final int BASELINE = 30;
        private static final int LINES = 2;
        private static final int SPECKS = 80;
        private static final int HOLES = 60;

        private final String name;
        private final Font[] fonts;
        private final boolean noise;

        Lettering(String name, Font[] fonts, boolean noise) {
            this.name = name;
            List<Font> loaded = new ArrayList<>();
            for (Font f : fonts) {
                if (f != null) {
                    loaded.add(f);
                }
            }
            // A data root without a font that loads draws in the JDK's own, which depends on the host.
            this.fonts = loaded.isEmpty() ? new Font[] {new Font(Font.SANS_SERIF, Font.BOLD, 1)} : loaded.toArray(Font[]::new);
            this.noise = noise;
        }

        @Override
        public String name() {
            return name;
        }

        @Override
        public boolean monochrome() {
            return true;
        }

        private record Letter(int font, int size, boolean bold, int slant, int lift, int turn, int gap) {}

        private record Drawing(String word, int left, Letter[] letters, int wave, int period, int phase, int[] lines, int[] specks,
                int[] holes) {}

        @Override
        public Supplier<BufferedImage> draw(String word, Stream rng) {
            String upper = word.toUpperCase(Locale.ROOT);
            int left = 4 + rng.nextInt(12);
            Letter[] letters = new Letter[upper.length()];
            for (int i = 0; i < letters.length; i++) {
                int font = rng.nextInt(fonts.length);
                int size = 26 + rng.nextInt(7);
                boolean bold = rng.nextBoolean();
                int slant = rng.nextInt(3) - 1;
                int lift = rng.nextInt(7) - 3;
                int turn = noise ? rng.nextInt(31) - 15 : 0;
                int gap = noise ? rng.nextInt(5) - 1 : 1 + rng.nextInt(6);
                letters[i] = new Letter(font, size, bold, slant, lift, turn, gap);
            }
            int wave = 0;
            int period = 1;
            int phase = 0;
            int[] lines = new int[0];
            int[] specks = new int[0];
            int[] holes = new int[0];
            if (noise) {
                wave = 2 + rng.nextInt(3);
                period = 30 + rng.nextInt(41);
                phase = rng.nextInt(360);
                lines = new int[LINES * 4];
                for (int i = 0; i < LINES; i++) {
                    lines[i * 4] = rng.nextInt(60);
                    lines[i * 4 + 1] = rng.nextInt(SleepImage.HEIGHT);
                    lines[i * 4 + 2] = 190 + rng.nextInt(64);
                    lines[i * 4 + 3] = rng.nextInt(SleepImage.HEIGHT);
                }
                specks = points(rng, SPECKS);
                holes = points(rng, HOLES);
            }
            Drawing d = new Drawing(upper, left, letters, wave, period, phase, lines, specks, holes);
            return () -> paint(d);
        }

        private static int[] points(Stream rng, int n) {
            int[] p = new int[n * 2];
            for (int i = 0; i < n; i++) {
                p[i * 2] = rng.nextInt(SleepImage.WIDTH - 1);
                p[i * 2 + 1] = rng.nextInt(SleepImage.HEIGHT);
            }
            return p;
        }

        private BufferedImage paint(Drawing d) {
            BufferedImage strip = new BufferedImage(STRIP, SleepImage.HEIGHT, BufferedImage.TYPE_BYTE_BINARY);
            Graphics2D g = strip.createGraphics();
            int width;
            try {
                g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_OFF);
                g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_OFF);
                g.setColor(Color.WHITE);
                FontRenderContext frc = new FontRenderContext(null, false, false);
                int x = 0;
                width = 0;
                for (int i = 0; i < d.letters.length && x < STRIP; i++) {
                    Letter l = d.letters[i];
                    AffineTransform shape = new AffineTransform();
                    shape.rotate(Math.toRadians(l.turn));
                    shape.shear(l.slant * 0.25, 0);
                    Font font = fonts[l.font].deriveFont((float) l.size).deriveFont(shape);
                    Shape glyph = font.createGlyphVector(frc, String.valueOf(d.word.charAt(i))).getOutline();
                    Rectangle bounds = glyph.getBounds();
                    Shape placed = AffineTransform.getTranslateInstance(x - bounds.x, BASELINE + l.lift).createTransformedShape(glyph);
                    g.fill(placed);
                    if (l.bold) {
                        g.setStroke(new BasicStroke(1.5f));
                        g.draw(placed);
                    }
                    width = Math.max(width, x + bounds.width + (l.bold ? 1 : 0));
                    x = Math.max(0, x + bounds.width + l.gap);
                }
            } finally {
                g.dispose();
            }
            width = Math.min(width, STRIP);

            BufferedImage out = new BufferedImage(SleepImage.WIDTH, SleepImage.HEIGHT, BufferedImage.TYPE_BYTE_BINARY);
            int room = SleepImage.WIDTH - 2 - d.left;
            int drawn = Math.min(width, room);
            for (int y = 0; y < SleepImage.HEIGHT; y++) {
                for (int x = 0; x < drawn; x++) {
                    int from = drawn == width ? x : (int) ((long) x * width / drawn);
                    int to = d.left + x;
                    int lifted = noise ? y - (int) Math.round(d.wave * Math.sin(2 * Math.PI * to / d.period + Math.toRadians(d.phase))) : y;
                    if (lifted >= 0 && lifted < SleepImage.HEIGHT && (strip.getRGB(from, lifted) & 0xFFFFFF) != 0) {
                        out.setRGB(to, y, 0xFFFFFFFF);
                    }
                }
            }
            if (noise) {
                Graphics2D o = out.createGraphics();
                try {
                    o.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_OFF);
                    o.setColor(Color.WHITE);
                    for (int i = 0; i < d.lines.length; i += 4) {
                        o.drawLine(d.lines[i], d.lines[i + 1], d.lines[i + 2], d.lines[i + 3]);
                    }
                } finally {
                    o.dispose();
                }
                for (int i = 0; i < d.specks.length; i += 2) {
                    out.setRGB(d.specks[i], d.specks[i + 1], 0xFFFFFFFF);
                }
                for (int i = 0; i < d.holes.length; i += 2) {
                    out.setRGB(d.holes[i], d.holes[i + 1], 0xFF000000);
                }
            }
            for (int y = 0; y < SleepImage.HEIGHT; y++) {
                out.setRGB(SleepImage.WIDTH - 1, y, 0xFF000000);
            }
            return out;
        }
    }
}
