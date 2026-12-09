package fastrsc.server.feed;

import java.util.Arrays;

/**
 * A watch request's body as {@code PUT /v1/feed/watch} reads it: {@code {"reader": "<id>", "players": [index, ...],
 * "views": [index, ...]}}, the first two once, {@code views} at most once and none when left out, nothing else, the
 * indexes whole numbers from 0 to a maximum, ascending and distinct once read.
 */
record FeedWatch(String reader, int[] players, int[] views) {

    /** The body {@code text}; {@link IllegalArgumentException} for one that does not read so, or an index past {@code max}. */
    static FeedWatch parse(String text, int max) {
        Reader r = new Reader(text);
        String reader = null;
        int[] players = null;
        int[] views = null;
        r.expect('{');
        do {
            String key = r.string();
            r.expect(':');
            switch (key) {
                case "reader" -> {
                    if (reader != null) {
                        throw new IllegalArgumentException("reader twice");
                    }
                    reader = r.string();
                }
                case "players" -> {
                    if (players != null) {
                        throw new IllegalArgumentException("players twice");
                    }
                    players = r.indexes(max);
                }
                case "views" -> {
                    if (views != null) {
                        throw new IllegalArgumentException("views twice");
                    }
                    views = r.indexes(max);
                }
                default -> throw new IllegalArgumentException("no such key: " + key);
            }
        } while (r.next(',', '}'));
        r.end();
        if (reader == null || players == null) {
            throw new IllegalArgumentException("a watch names its reader and its players");
        }
        return new FeedWatch(
                reader,
                Arrays.stream(players).sorted().distinct().toArray(),
                views == null ? new int[0] : Arrays.stream(views).sorted().distinct().toArray());
    }

    private static final class Reader {
        private final String s;
        private int i;

        Reader(String s) {
            this.s = s;
        }

        private void ws() {
            while (i < s.length() && Character.isWhitespace(s.charAt(i))) {
                i++;
            }
        }

        void expect(char c) {
            ws();
            if (i >= s.length() || s.charAt(i) != c) {
                throw new IllegalArgumentException("expected " + c + " at " + i);
            }
            i++;
        }

        /** Past {@code more} (true) or {@code close} (false). */
        boolean next(char more, char close) {
            ws();
            if (i < s.length() && s.charAt(i) == more) {
                i++;
                return true;
            }
            expect(close);
            return false;
        }

        void end() {
            ws();
            if (i != s.length()) {
                throw new IllegalArgumentException("text after the body");
            }
        }

        /** A string of printable ASCII without escapes: an id's and a key's. */
        String string() {
            expect('"');
            int from = i;
            while (i < s.length() && s.charAt(i) != '"') {
                char c = s.charAt(i);
                if (c < 0x20 || c > 0x7E || c == '\\') {
                    throw new IllegalArgumentException("a string of other than plain characters");
                }
                i++;
            }
            if (i >= s.length()) {
                throw new IllegalArgumentException("a string without its end");
            }
            return s.substring(from, i++);
        }

        private static boolean digit(char c) {
            return c >= '0' && c <= '9';
        }

        int[] indexes(int max) {
            expect('[');
            ws();
            if (i < s.length() && s.charAt(i) == ']') {
                i++;
                return new int[0];
            }
            int[] out = new int[8];
            int n = 0;
            do {
                ws();
                int from = i;
                while (i < s.length() && digit(s.charAt(i)) && i - from < 6) {
                    i++;
                }
                if (i == from || i < s.length() && digit(s.charAt(i))) {
                    throw new IllegalArgumentException("an index that is not a whole number up to " + max);
                }
                int v = Integer.parseInt(s, from, i, 10);
                if (v > max) {
                    throw new IllegalArgumentException("an index past " + max + ": " + v);
                }
                if (n == out.length) {
                    out = Arrays.copyOf(out, n * 2);
                }
                out[n++] = v;
            } while (next(',', ']'));
            return Arrays.copyOf(out, n);
        }
    }
}
