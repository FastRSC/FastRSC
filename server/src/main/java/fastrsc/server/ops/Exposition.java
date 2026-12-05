package fastrsc.server.ops;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Prometheus's text exposition format, version 0.0.4: each metric family once, its {@code # HELP} and {@code # TYPE},
 * then every sample of it, whichever source wrote them. Label values are escaped as the format asks (a backslash, a
 * double quote, a newline).
 */
public final class Exposition {

    private record Family(String type, String help, List<String> samples) {}

    private final Map<String, Family> families = new LinkedHashMap<>();

    /** A label set: {@code key, value, key, value, ...}. */
    public static String[] labels(String... keysAndValues) {
        return keysAndValues;
    }

    public void counter(String name, String help, String[] labels, double value) {
        sample(name, "counter", help, name, labels, value);
    }

    public void gauge(String name, String help, String[] labels, double value) {
        sample(name, "gauge", help, name, labels, value);
    }

    /**
     * A histogram from per-bucket counts (not cumulative): {@code counts[i]} observations at most {@code bounds[i]}
     * and above the bound before, the last count past every bound.
     */
    public void histogram(String name, String help, String[] labels, double[] bounds, long[] counts, double sum) {
        long cumulative = 0;
        for (int i = 0; i < bounds.length; i++) {
            cumulative += counts[i];
            sample(name, "histogram", help, name + "_bucket", with(labels, "le", number(bounds[i])), cumulative);
        }
        cumulative += counts[bounds.length];
        sample(name, "histogram", help, name + "_bucket", with(labels, "le", "+Inf"), cumulative);
        sample(name, "histogram", help, name + "_sum", labels, sum);
        sample(name, "histogram", help, name + "_count", labels, cumulative);
    }

    private void sample(String family, String type, String help, String name, String[] labels, double value) {
        Family f = families.computeIfAbsent(family, k -> new Family(type, help, new ArrayList<>()));
        StringBuilder b = new StringBuilder(name);
        if (labels.length > 0) {
            b.append('{');
            for (int i = 0; i < labels.length; i += 2) {
                if (i > 0) {
                    b.append(',');
                }
                b.append(labels[i]).append("=\"");
                escape(b, labels[i + 1]);
                b.append('"');
            }
            b.append('}');
        }
        f.samples().add(b.append(' ').append(number(value)).toString());
    }

    private static String[] with(String[] labels, String key, String value) {
        String[] out = java.util.Arrays.copyOf(labels, labels.length + 2);
        out[labels.length] = key;
        out[labels.length + 1] = value;
        return out;
    }

    private static void escape(StringBuilder b, String v) {
        for (int i = 0; i < v.length(); i++) {
            char c = v.charAt(i);
            switch (c) {
                case '\\' -> b.append("\\\\");
                case '"' -> b.append("\\\"");
                case '\n' -> b.append("\\n");
                default -> b.append(c);
            }
        }
    }

    static String number(double v) {
        if (v == Math.rint(v) && Math.abs(v) < 1e15) {
            return Long.toString((long) v);
        }
        return Double.isNaN(v) ? "NaN" : Double.isInfinite(v) ? (v > 0 ? "+Inf" : "-Inf") : Double.toString(v);
    }

    /** The families in the order they were first written. */
    public String text() {
        StringBuilder b = new StringBuilder();
        families.forEach((name, f) -> {
            b.append("# HELP ").append(name).append(' ').append(f.help()).append('\n');
            b.append("# TYPE ").append(name).append(' ').append(f.type()).append('\n');
            for (String s : f.samples()) {
                b.append(s).append('\n');
            }
        });
        return b.toString();
    }
}
