import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepImage;
import fastrsc.server.player.SleepwordList;
import fastrsc.server.player.SleepwordStrategy;
import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import java.awt.Font;
import java.awt.image.BufferedImage;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.List;
import java.util.zip.CRC32;
import java.util.zip.GZIPOutputStream;

/**
 * Writes sleep-lettering.txt.gz: the plain and noisy strategies' pictures of every word of a data root's list as
 * {@code SleepwordBake bake <data root> <out> --strategy <kind> --seed 7 --variants 2} draws and paints them, with AWT and
 * the JDK's PNG writer, for the Rust painter to match byte for byte. Run against the server's jar, with the data root
 * whose {@code conf/server} holds the words and the font:
 *
 * <pre>java -cp fastrsc-server.jar rust/daemon/tests/vectors/LetteringVectors.java DATA_ROOT rust/daemon/tests/vectors</pre>
 *
 * <p>Lines are tab-separated: {@code word INDEX WORD KIND PNG RLE}, PNG the CRC-32 of each variant's file
 * ({@code SleepImage.png}), comma-separated, and RLE that of the first variant's run-length image
 * ({@code SleepImage.runLength}); and {@code full INDEX KIND PNG}, the first variant's whole file of a few words, in hex.
 */
public final class LetteringVectors {

    static final long SEED = 7;
    static final int VARIANTS = 2;
    static final String[] KINDS = {"plain", "noisy"};
    static final int[] FULL = {0, 1, 2159, 6561};

    public static void main(String[] args) throws Exception {
        Path root = Path.of(args[0]);
        List<String> words = SleepwordList.read(root.resolve("conf").resolve("server").resolve("words.list"));
        StringBuilder out = new StringBuilder();
        for (String kind : KINDS) {
            Streams streams = Streams.seeded(SEED);
            streams.untracked();
            Font[] fonts = Captcha.fonts(root);
            Font[] sized = Captcha.sized(fonts, streams);
            SleepwordStrategy s = SleepwordStrategy.of(kind, fonts, () -> sized);
            for (int w = 0; w < words.size(); w++) {
                Stream rng = streams.stream("sleepword-bake", w);
                StringBuilder pngs = new StringBuilder();
                String rle = null;
                byte[] first = null;
                for (int k = 0; k < VARIANTS; k++) {
                    BufferedImage picture = s.draw(words.get(w), rng).get();
                    byte[] png = SleepImage.png(picture);
                    pngs.append(k == 0 ? "" : ",").append(crc(png));
                    if (k == 0) {
                        first = png;
                        rle = crc(SleepImage.runLength(picture));
                    }
                }
                out.append("word\t").append(w).append('\t').append(words.get(w)).append('\t').append(kind).append('\t')
                        .append(pngs).append('\t').append(rle).append('\n');
                for (int f : FULL) {
                    if (f == w) {
                        out.append("full\t").append(w).append('\t').append(kind).append('\t')
                                .append(HexFormat.of().formatHex(first)).append('\n');
                    }
                }
            }
        }
        Path file = Path.of(args[1]).resolve("sleep-lettering.txt.gz");
        try (OutputStream o = new GZIPOutputStream(Files.newOutputStream(file))) {
            o.write(out.toString().getBytes(StandardCharsets.UTF_8));
        }
    }

    static String crc(byte[] b) {
        CRC32 c = new CRC32();
        c.update(b);
        return String.format("%08x", c.getValue());
    }
}
