package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.zip.GZIPInputStream;
import org.junit.jupiter.api.Test;

/**
 * A bundle's bytes as the viewer's bundle worker reads them: the gzip, the head, the index of entries and the cells in
 * the index's order, and the bands of sector rows a plane is cut into.
 */
class MeshBundlesTest {

    private static byte[] gunzip(byte[] gz) throws IOException {
        try (InputStream in = new GZIPInputStream(new ByteArrayInputStream(gz))) {
            return in.readAllBytes();
        }
    }

    private static byte[] cell(int size, int fill) {
        byte[] b = new byte[size];
        Arrays.fill(b, (byte) fill);
        return b;
    }

    @Test
    void aBundleIsItsHeadThenItsIndexThenItsCellsInRowsOfBThenAThenKind() throws IOException {
        List<MeshBundles.Part> parts = MeshBundles.pack(List.of(
                new MeshBundles.Entry(50, 51, 0, new byte[] {1, 2, 3}),
                new MeshBundles.Entry(49, 51, 2, new byte[] {4}),
                new MeshBundles.Entry(49, 51, 0, new byte[] {}),
                new MeshBundles.Entry(52, 50, 7, new byte[] {5, 6})));
        assertEquals(1, parts.size());
        MeshBundles.Part p = parts.getFirst();
        byte[] want = HexFormat.of()
                .parseHex(String.join(
                        "",
                        "52534342", // magic, "RSCB"
                        "0001", // bundle format 1
                        "0004", // four entries
                        "343207" + "00000002", // a 52, b 50, kind 7: 2 bytes
                        "313300" + "00000000", // a 49, b 51, kind 0: none
                        "313302" + "00000001", // a 49, b 51, kind 2: 1 byte
                        "323300" + "00000003", // a 50, b 51, kind 0: 3 bytes
                        "0506",
                        "04",
                        "010203"));
        byte[] got = gunzip(p.gzipped());
        assertArrayEquals(want, got, HexFormat.of().formatHex(got));
        assertEquals(want.length, p.rawBytes(), "its size unpacked, which the viewer sizes its buffer by");
        assertEquals(50, p.bMin());
        assertEquals(51, p.bMax());
        assertEquals(4, p.entries());
        // The worker tells a gzipped bundle from one a server already unzipped by these two bytes.
        assertEquals(0x1f, p.gzipped()[0] & 0xff);
        assertEquals(0x8b, p.gzipped()[1] & 0xff);
    }

    @Test
    void aPlaneIsCutIntoBandsOfWholeSectorRowsOfAtMostThePartSize() throws IOException {
        int half = MeshBundles.PART_RAW_BYTES / 2;
        List<MeshBundles.Entry> entries = new ArrayList<>();
        // Rows 10 and 11 fit one part together; row 12 does not fit beside them; row 13 alone is over the size.
        entries.add(new MeshBundles.Entry(1, 10, 0, cell(half - 64, 1)));
        entries.add(new MeshBundles.Entry(1, 11, 0, cell(half - 64, 2)));
        entries.add(new MeshBundles.Entry(1, 12, 0, cell(64, 3)));
        entries.add(new MeshBundles.Entry(2, 12, 1, cell(half, 4)));
        entries.add(new MeshBundles.Entry(1, 13, 0, cell(MeshBundles.PART_RAW_BYTES, 5)));
        entries.add(new MeshBundles.Entry(2, 13, 0, cell(1, 6)));
        List<MeshBundles.Part> parts = MeshBundles.pack(entries);
        assertEquals(3, parts.size());
        int[][] rows = {{10, 11, 2}, {12, 12, 2}, {13, 13, 2}};
        for (int i = 0; i < parts.size(); i++) {
            MeshBundles.Part p = parts.get(i);
            assertEquals(rows[i][0], p.bMin(), "part " + i);
            assertEquals(rows[i][1], p.bMax(), "part " + i);
            assertEquals(rows[i][2], p.entries(), "part " + i);
            assertEquals(p.rawBytes(), gunzip(p.gzipped()).length, "part " + i);
        }
    }
}
