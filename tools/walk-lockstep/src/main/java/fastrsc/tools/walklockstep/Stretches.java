package fastrsc.tools.walklockstep;

import java.util.ArrayList;
import java.util.List;

/**
 * A walker's stretches file (bot-lang-rs/walk's {@code stretches} example), tab-separated, coordinates as {@code x y}:
 * {@code stretch <case> <probe> <start>}, then {@code tick <n> <pos> [<tiles>...]} each tick, then {@code end <tile>
 * <ticks>} or {@code lost <tile>}; and {@code escape <landing> <dx> <dy> <ours>} lines.
 */
record Stretches(List<Stretch> stretches, List<Escape> escapes) {

    /** A tile, packed {@code y << 16 | x}. */
    static int tile(int x, int y) {
        return y << 16 | x;
    }

    static int x(int tile) {
        return tile & 0xFFFF;
    }

    static int y(int tile) {
        return tile >>> 16;
    }

    static String show(int tile) {
        return tile < 0 ? "-" : x(tile) + "," + y(tile);
    }

    /**
     * A tick of a stretch: the walk sent before it (its tiles, the next one first; empty for none) and where the walker
     * expects the bot after it.
     */
    record Tick(int n, int pos, int[] walk) {}

    /**
     * One stretch: its case, probe, start and ticks; how it ends: on {@code end} after {@code endTicks}, or lost there
     * ({@code lost}).
     */
    record Stretch(int ordinal, String name, int probe, int start, List<Tick> ticks, int end, int endTicks, boolean lost) {

        /** Where the walker expects the bot after tick {@code n}, 0 the start. */
        int expected(int n) {
            return n == 0 ? start : ticks.get(n - 1).pos();
        }
    }

    /** A step from a fully blocked landing by {@code dx}, {@code dy}; {@code ours} when the walker's map takes it. */
    record Escape(int landing, int dx, int dy, boolean ours) {

        int target() {
            return tile(x(landing) + dx, y(landing) + dy);
        }

        boolean diagonal() {
            return dx != 0 && dy != 0;
        }
    }

    static Stretches parse(String text) {
        List<Stretch> stretches = new ArrayList<>();
        List<Escape> escapes = new ArrayList<>();
        String name = null;
        int probe = 0;
        int start = 0;
        List<Tick> ticks = null;
        int line = 0;
        for (String l : text.split("\n")) {
            line++;
            if (l.isBlank()) {
                continue;
            }
            String[] f = l.split("\t");
            try {
                switch (f[0]) {
                    case "stretch" -> {
                        if (ticks != null) {
                            throw new IllegalArgumentException("a stretch before the last one ended");
                        }
                        name = f[1];
                        probe = Integer.parseInt(f[2]);
                        start = tile(f, 3);
                        ticks = new ArrayList<>();
                    }
                    case "tick" -> {
                        int n = Integer.parseInt(f[1]);
                        if (ticks == null || n != ticks.size() + 1) {
                            throw new IllegalArgumentException("tick " + n + " out of order");
                        }
                        if ((f.length - 4) % 2 != 0) {
                            throw new IllegalArgumentException("odd coordinates");
                        }
                        int[] walk = new int[(f.length - 4) / 2];
                        for (int i = 0; i < walk.length; i++) {
                            walk[i] = tile(f, 4 + 2 * i);
                        }
                        ticks.add(new Tick(n, tile(f, 2), walk));
                    }
                    case "end", "lost" -> {
                        if (ticks == null) {
                            throw new IllegalArgumentException(f[0] + " with no stretch");
                        }
                        boolean lost = f[0].equals("lost");
                        int endTicks = lost ? ticks.size() : Integer.parseInt(f[3]);
                        if (endTicks != ticks.size()) {
                            throw new IllegalArgumentException("ends after " + endTicks + " ticks, has " + ticks.size());
                        }
                        stretches.add(new Stretch(stretches.size(), name, probe, start, List.copyOf(ticks), tile(f, 1), endTicks, lost));
                        ticks = null;
                    }
                    case "escape" -> escapes.add(new Escape(tile(f, 1), Integer.parseInt(f[3]), Integer.parseInt(f[4]),
                            f[5].equals("1")));
                    default -> throw new IllegalArgumentException("unknown line kind " + f[0]);
                }
            } catch (RuntimeException e) {
                throw new IllegalArgumentException("line " + line + ": " + e.getMessage(), e);
            }
        }
        if (ticks != null) {
            throw new IllegalArgumentException("the last stretch has no end");
        }
        return new Stretches(List.copyOf(stretches), List.copyOf(escapes));
    }

    private static int tile(String[] f, int i) {
        return tile(Integer.parseInt(f[i]), Integer.parseInt(f[i + 1]));
    }
}
