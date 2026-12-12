package openrsc.maprender.bake;

import java.nio.file.Path;
import java.util.List;
import java.util.function.IntPredicate;

/**
 * One atlas a sprite baker writes: into {@code dir}, in the files and format it always writes, holding the ids
 * {@code only} takes among those it bakes. A baker given several draws each id once, whichever sheets want it.
 */
public record Sheet(Path dir, IntPredicate only) {

    /** A sheet of every id the baker bakes. */
    public static Sheet all(Path dir) {
        return new Sheet(dir, id -> true);
    }

    static boolean anyTakes(List<Sheet> sheets, int id) {
        for (Sheet s : sheets) {
            if (s.only().test(id)) {
                return true;
            }
        }
        return false;
    }
}
