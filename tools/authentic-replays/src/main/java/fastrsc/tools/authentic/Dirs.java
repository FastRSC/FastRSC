package fastrsc.tools.authentic;

/** A directory outside the checkout a tool reads: the value it was given, else an environment variable. */
final class Dirs {

    private Dirs() {}

    /** {@code given} when it is not null, else {@code variable}'s value; fails naming both when neither is there. */
    static String of(String given, String variable, String how) {
        if (given != null) {
            return given;
        }
        String v = System.getenv(variable);
        if (v == null || v.isEmpty()) {
            throw new IllegalArgumentException("give " + how + ", or set " + variable);
        }
        return v;
    }
}
