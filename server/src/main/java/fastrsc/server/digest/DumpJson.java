package fastrsc.server.digest;

/** The dump's JSON (record/replay §10.6, Dump), written field by field as {@link Fields} gives them. */
public final class DumpJson implements Fields {

    private final StringBuilder sb = new StringBuilder(1 << 16);
    private final boolean[] first = new boolean[32];
    private final char[] closers = new char[32];
    private int depth;

    public DumpJson() {
        first[0] = true;
    }

    @Override
    public void num(String name, long v) {
        name(name);
        sb.append(v);
    }

    @Override
    public void bool(String name, boolean v) {
        name(name);
        sb.append(v);
    }

    @Override
    public void str(String name, String v) {
        name(name);
        quote(v);
    }

    @Override
    public void optStr(String name, String v) {
        name(name);
        if (v == null) {
            sb.append("null");
        } else {
            quote(v);
        }
    }

    @Override
    public void list(String name, int count) {
        open(name, '[', ']');
    }

    @Override
    public void item() {
        open(null, '{', '}');
    }

    @Override
    public void close() {
        sb.append(closers[depth--]);
    }

    public void object(String name) {
        open(name, '{', '}');
    }

    public void array(String name) {
        open(name, '[', ']');
    }

    public void hex(String name, long v) {
        name(name);
        sb.append('"').append(String.format("%016x", v)).append('"');
    }

    private void open(String name, char open, char close) {
        name(name);
        sb.append(open);
        depth++;
        first[depth] = true;
        closers[depth] = close;
    }

    private void name(String name) {
        if (!first[depth]) {
            sb.append(',');
        }
        first[depth] = false;
        if (name != null) {
            quote(name);
            sb.append(':');
        }
    }

    private void quote(String s) {
        sb.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' -> sb.append("\\\"");
                case '\\' -> sb.append("\\\\");
                case '\n' -> sb.append("\\n");
                case '\r' -> sb.append("\\r");
                case '\t' -> sb.append("\\t");
                default -> {
                    if (c < 0x20 || (c >= 0x7F && c <= 0x9F) || c == ' ' || c == ' ') {
                        sb.append(String.format("\\u%04x", (int) c));
                    } else {
                        sb.append(c);
                    }
                }
            }
        }
        sb.append('"');
    }

    @Override
    public String toString() {
        return sb.toString();
    }
}
