package fastrsc.tools.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class RecordingsTest {

    @TempDir
    Path root;

    /** A replay directory with the given keys and an empty server stream. */
    private Path replay(String relative, byte[] keys) throws IOException {
        Path dir = Files.createDirectories(root.resolve(relative));
        Files.write(dir.resolve("keys.bin"), keys);
        Files.write(dir.resolve("in.bin"), new byte[] {-1, -1, -1, -1});
        return dir;
    }

    private static byte[] keys(int first) {
        byte[] b = new byte[16];
        for (int i = 0; i < 16; i++) {
            b[i] = (byte) (first + i);
        }
        return b;
    }

    @Test
    void anIdIsTheFirstEightHexDigitsOfTheKeysHash() {
        assertEquals("R-374708ff", Recordings.id(new byte[16]));
        assertEquals("R-be45cb26", Recordings.id(keys(0)));
        assertTrue(Recordings.ID.matcher(Recordings.id(keys(7))).matches());
    }

    @Test
    void copiesShareOneIdAndTheKeptOneComesFirst() throws IOException {
        replay("rscplus-supplemental-replays/b/copy", keys(0));
        Path original = replay("rscplus-replays/a/original", keys(0));
        replay("rscplus-replays/a/other", keys(1));
        var index = Recordings.index(Archive.entries(root));
        assertEquals(2, index.size());
        assertEquals(2, index.get("R-be45cb26").size());
        assertEquals(original, Recordings.resolve(root, "R-be45cb26"));
    }

    @Test
    void citationsByPathBecomeIds() throws IOException {
        replay("rscplus-replays/a/name with `ticks` in it", keys(0));
        replay("rscplus-supplemental-replays/b/plain", keys(1));
        Path in = root.resolve("in.txt");
        Path out = root.resolve("out.txt");
        Files.writeString(in, "seen; Open-RSC/rscplus-replays `a/name with `ticks` in it` at 0:00:01.00, server packet 3 | "
            + "RSCPlus/rscplus-supplemental-replays `b/plain` at 0:00:02.00, server packet 4; "
            + "Open-RSC/rscplus-replays `a/gone` at 0:00:03.00\n");
        PrintStream was = System.out;
        ByteArrayOutputStream said = new ByteArrayOutputStream();
        System.setOut(new PrintStream(said, true, StandardCharsets.UTF_8));
        try {
            Recordings.main(new String[] {root.toString(), "rewrite", in.toString(), out.toString()});
        } finally {
            System.setOut(was);
        }
        assertEquals("seen; R-be45cb26 at 0:00:01.00, server packet 3 | " + Recordings.id(keys(1)) + " at 0:00:02.00, server packet 4; "
            + "Open-RSC/rscplus-replays `a/gone` at 0:00:03.00\n", Files.readString(out));
        assertTrue(said.toString(StandardCharsets.UTF_8).startsWith("2 citations rewritten, 1 naming no recording"));
    }
}
