package fastrsc.world.golden;

import java.io.IOException;
import java.nio.file.Path;

/**
 * {@code Vectors <directory>} writes every vector file the Rust port's {@code rust/world} tests read:
 * {@link OrgJsonVectors}', {@link Bzip2Vectors}' and {@link InflateVectors}'.
 */
public final class Vectors {

    private Vectors() {
    }

    public static void main(String[] args) throws IOException {
        Path dir = Path.of(args[0]);
        OrgJsonVectors.main(new String[] {dir.resolve("org_json.txt").toString()});
        Bzip2Vectors.main(new String[] {dir.toString()});
        InflateVectors.main(new String[] {dir.resolve("inflate.txt").toString()});
    }
}
