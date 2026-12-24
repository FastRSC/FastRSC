import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.live.WorldWire.Changes;
import openrsc.livemap.live.WorldWire.Chat;
import openrsc.livemap.live.WorldWire.Keys;
import openrsc.livemap.live.WorldWire.TickTime;

/**
 * Writes the encoder's failures (world-wire-failures.txt): frames whose values Java's {@code WorldWire} throws on, each
 * a negative varint followed by a later rule the frame also breaks, or a later rule alone, and what Java threw: its
 * {@code toString}, the first throw ending the frame. The Rust test (world_wire.rs) builds each case by its name. Run
 * against the server's jar:
 *
 * <pre>java -cp fastrsc-server.jar rust/map/tests/vectors/WorldWireFailureVectors.java &gt; rust/map/tests/vectors/world-wire-failures.txt</pre>
 *
 * Lines are tab-separated: the case's name, then what Java threw.
 */
public class WorldWireFailureVectors {

    static final int W = 22;
    static final int X = 2;
    static final int Z = 3;
    static final int NAME = 4;
    static final int FLAGS = 18;
    static final int WORN = 21;

    /** A player's row at 120, 650 named {@code name}. */
    static List<Object> row(long key, String name) {
        Object[] r = new Object[W];
        r[0] = key;
        r[1] = 0L;
        r[X] = 120L;
        r[Z] = 650L;
        r[NAME] = name;
        return new ArrayList<>(Arrays.asList(r));
    }

    static List<Object> with(List<Object> row, int col, Object v) {
        List<Object> r = new ArrayList<>(row);
        r.set(col, v);
        return r;
    }

    interface Frame {
        byte[] write();
    }

    static void tryCase(String name, Frame f) {
        String threw;
        try {
            f.write();
            threw = "-";
        } catch (RuntimeException e) {
            threw = e.toString();
        }
        System.out.println(name + "\t" + threw);
    }

    static byte[] tick(Map<String, Changes> classes, List<Chat> chat, List<TickTime> ticks) {
        return WorldWire.tick(9, false, classes, chat, null, List.of(), List.of(), ticks, List.of());
    }

    public static void main(String[] args) {
        // A full row placed at a negative x, then a patch of a key the reader does not hold.
        tryCase("negative-place-then-unheld-patch", () -> {
            Changes c = new Changes(Keys.of(List.of(1L)));
            c.full(2, with(row(2, "Bo"), X, -5L));
            c.patch(7, row(7, "Cy"), with(row(7, "Cy"), X, 121L));
            return tick(Map.of("players", c), List.of(), List.of());
        });
        // Negative flags on a full row, then a later full row's worn items that do not read.
        tryCase("negative-flags-then-bad-worn", () -> {
            Changes c = new Changes();
            c.full(1, with(row(1, "Al"), FLAGS, -1L));
            c.full(2, with(row(2, "Bo"), WORN, "junk"));
            return tick(Map.of("players", c), List.of(), List.of());
        });
        // A negative id on a mob, then a chat line of no known kind.
        tryCase("negative-id-then-unknown-chat-kind", () -> {
            Changes c = new Changes();
            c.full(1, with(row(1, "Al"), 1, -1L));
            Chat line = new Chat("shout", "Al", 1, null, "hi", 0, 0, false, List.of());
            return tick(Map.of("npcs", c), List.of(line), List.of());
        });
        // A tick timed after the frame's, then a scenery row gone that the reader does not hold.
        tryCase("negative-time-then-unheld-gone", () -> {
            Changes c = new Changes();
            c.gone(44);
            Map<String, Changes> classes = new LinkedHashMap<>();
            classes.put("objects", c);
            return tick(classes, List.of(), List.of(new TickTime(12, 1, 1, -1, -1)));
        });
        // A negative x on a patch, then a later patch's row without a place.
        tryCase("negative-patch-then-row-without-place", () -> {
            Changes c = new Changes(Keys.of(List.of(1L, 2L)));
            c.full(3, with(row(3, "Cy"), Z, -9L));
            c.patch(2, row(2, "Bo"), with(with(row(2, "Bo"), X, null), Z, null));
            return tick(Map.of("players", c), List.of(), List.of());
        });
        // The later rules alone.
        tryCase("bad-worn", () -> {
            Changes c = new Changes();
            c.full(1, with(row(1, "Al"), WORN, "junk"));
            return tick(Map.of("players", c), List.of(), List.of());
        });
        tryCase("worn-not-a-number", () -> {
            Changes c = new Changes();
            c.full(1, with(row(1, "Al"), WORN, "1:x:2"));
            return tick(Map.of("players", c), List.of(), List.of());
        });
        tryCase("row-without-place", () -> {
            Changes c = new Changes(Keys.of(List.of(2L)));
            c.patch(2, row(2, "Bo"), with(row(2, "Bo"), X, null));
            return tick(Map.of("players", c), List.of(), List.of());
        });
        tryCase("unheld-gone", () -> {
            Changes c = new Changes();
            c.gone(5);
            return tick(Map.of("ground", c), List.of(), List.of());
        });
        tryCase("chat-read-apart", () -> {
            Chat a = new Chat("public", "Al", 1, null, "a", 3, 100, false, List.of());
            Chat b = new Chat("public", "Al", 1, null, "b", 4, 101, false, List.of());
            return tick(Map.of(), List.of(a, b), List.of());
        });
        tryCase("chat-heard-out-of-order", () -> {
            Chat a = new Chat("public", "Al", 1, null, "a", 3, 100, false, List.of(5L, 4L));
            return tick(Map.of(), List.of(a), List.of());
        });
        tryCase("negative-interval-hello", () -> WorldWire.hello(1, "r", "W1", -3, 640));
        tryCase("fine", () -> tick(Map.of("players", fullOf(row(1, "Al"))), List.of(), List.of()));
    }

    static Changes fullOf(List<Object> row) {
        Changes c = new Changes();
        c.full((Long) row.get(0), row);
        return c;
    }
}
