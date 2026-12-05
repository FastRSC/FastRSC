package fastrsc.load;

import java.nio.file.Path;
import java.util.Map;

/** The directories outside the checkout a bench reads or writes: an option, else an environment variable. */
final class Dirs {

    private Dirs() {}

    /** {@code --option}'s path, else {@code variable}'s with {@code under} resolved in it; fails naming both when neither is set. */
    static Path of(Map<String, String> opts, String option, String variable, String under) {
        String o = opts.get(option);
        if (o != null) {
            return Path.of(o);
        }
        String v = System.getenv(variable);
        if (v == null || v.isEmpty()) {
            throw new IllegalArgumentException("give --" + option + "=<path>, or set " + variable);
        }
        return Path.of(v).resolve(under);
    }
}
