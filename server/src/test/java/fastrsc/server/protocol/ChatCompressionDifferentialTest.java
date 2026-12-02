package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * {@link ChatCompression} against the reference's {@code StringUtil.compressMessage} and {@code decompressMessage}
 * (StringUtil.java:297-399): lines of every character the code has and of ones it does not, past its 80 and 100
 * characters, and random bytes, among them ones that decode past a hundred characters and throw on both sides.
 */
@Tag("differential")
class ChatCompressionDifferentialTest {

    private static final String UTIL = "com.openrsc.server.util.rsc.StringUtil";

    private static Reference ref;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private static List<String> lines(Random r) {
        List<String> out = new ArrayList<>(List.of("", " ", "a", "Hello there, how are you?", "@red@coloured @gre@line", "%s 100% sure",
                "WHY. ARE! you shouting?", "z".repeat(80), "w".repeat(81), "q".repeat(200), "naïve € ¡ÿ", "tab\there", "中文"));
        for (int i = 0; i < 2000; i++) {
            StringBuilder b = new StringBuilder();
            for (int n = r.nextInt(i < 1000 ? 30 : 110); n > 0; n--) {
                b.append((char) (i % 3 == 0 ? r.nextInt(0x180) : 32 + r.nextInt(95)));
            }
            out.add(b.toString());
        }
        return out;
    }

    @Test
    void compressionIsTheReferences() {
        for (String line : lines(new Random(203))) {
            byte[] theirs = (byte[]) ref.callStatic(UTIL, "compressMessage", line);
            assertArrayEquals(theirs, ChatCompression.compress(line), line);
        }
    }

    @Test
    void decompressionIsTheReferences() {
        Random r = new Random(203);
        List<byte[]> inputs = new ArrayList<>();
        for (String line : lines(r)) {
            inputs.add(ChatCompression.compress(line));
        }
        for (int i = 0; i < 3000; i++) {
            byte[] b = new byte[r.nextInt(i < 2000 ? 50 : 120)];
            r.nextBytes(b);
            inputs.add(b);
        }
        int threw = 0;
        for (byte[] in : inputs) {
            String theirs;
            try {
                theirs = (String) ref.callStatic(UTIL, "decompressMessage", (Object) in.clone());
            } catch (Reference.Thrown e) {
                assertThrows(RuntimeException.class, () -> ChatCompression.decompress(in));
                threw++;
                continue;
            }
            assertEquals(theirs, ChatCompression.decompress(in), HexFormat.of().formatHex(in));
        }
        System.out.printf("%d inputs decompressed, %d threw on both sides%n", inputs.size(), threw);
    }
}
