package openrsc.maprender.bake;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.zip.Deflater;
import java.util.zip.GZIPOutputStream;

/**
 * Packs one plane's cell files into a few gzip-compressed bundles, so a viewer fetches a floor in a handful of
 * requests rather than one per cell.
 *
 * <p>A bundle, once gunzipped, is big-endian: u32 {@code 0x52534342}; u16 format 1; u16 entry count; per entry u8
 * sector a, u8 sector b, u8 kind and u32 length; then each entry's cell file in that order. The index comes first, so
 * a reader can hand each cell on as soon as its bytes have arrived. A plane is cut into bands of whole sector rows
 * ({@code b}), each at most {@link #PART_RAW_BYTES} before compression unless one row alone is more.
 */
public final class MeshBundles {

    /** The most cell bytes, before compression, one bundle holds; a floor needing more is cut into parts. */
    public static final int PART_RAW_BYTES = 12 << 20;

    static final int MAGIC = 0x52534342;
    static final int FORMAT = 1;

    /** One cell file of {@code kind} (an index into the exporter's kind names) for sectors {@code (a, b)}. */
    public record Entry(int a, int b, int kind, byte[] bytes) {}

    /** One bundle: the gzipped bytes, their size unzipped, and the sector rows it covers. */
    public record Part(byte[] gzipped, int rawBytes, int bMin, int bMax, int entries) {}

    /** {@code entries} of one plane as bundles, in rows of {@code b} and then {@code a}. */
    public static List<Part> pack(List<Entry> entries) {
        List<Entry> sorted = new ArrayList<>(entries);
        sorted.sort(Comparator.comparingInt(Entry::b).thenComparingInt(Entry::a).thenComparingInt(Entry::kind));
        List<Part> parts = new ArrayList<>();
        int i = 0;
        while (i < sorted.size()) {
            int raw = 0;
            int j = i;
            while (j < sorted.size()) {
                int row = sorted.get(j).b();
                int k = j;
                int rowBytes = 0;
                while (k < sorted.size() && sorted.get(k).b() == row) {
                    rowBytes += sorted.get(k).bytes().length;
                    k++;
                }
                if (j > i && raw + rowBytes > PART_RAW_BYTES) {
                    break;
                }
                raw += rowBytes;
                j = k;
            }
            List<Entry> band = sorted.subList(i, j);
            byte[] unpacked = encode(band);
            parts.add(new Part(
                    gzip(unpacked),
                    unpacked.length,
                    band.getFirst().b(),
                    band.getLast().b(),
                    band.size()));
            i = j;
        }
        return parts;
    }

    static byte[] encode(List<Entry> band) {
        try {
            ByteArrayOutputStream bos = new ByteArrayOutputStream(1 << 20);
            DataOutputStream out = new DataOutputStream(bos);
            out.writeInt(MAGIC);
            out.writeShort(FORMAT);
            out.writeShort(band.size());
            for (Entry e : band) {
                out.writeByte(e.a());
                out.writeByte(e.b());
                out.writeByte(e.kind());
                out.writeInt(e.bytes().length);
            }
            for (Entry e : band) {
                out.write(e.bytes());
            }
            out.flush();
            return bos.toByteArray();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** {@code raw} gzipped at the best compression, as a viewer's {@code DecompressionStream} reads it. */
    public static byte[] gzip(byte[] raw) {
        ByteArrayOutputStream bos = new ByteArrayOutputStream(raw.length / 4);
        try (OutputStream gz = new BestGzip(bos)) {
            gz.write(raw);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return bos.toByteArray();
    }

    private static final class BestGzip extends GZIPOutputStream {
        BestGzip(OutputStream out) throws IOException {
            super(out, 1 << 16);
            def.setLevel(Deflater.BEST_COMPRESSION);
        }
    }

    private MeshBundles() {}
}
