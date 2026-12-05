package fastrsc.content.plugins.authentic.quests.members.touristtrap;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import java.util.function.Predicate;

/** What the guards' scenes' live tests share: names that fix the draws, both keys held, and the tick a line arrives. */
final class GuardScene {

    /** {@code ItemId.CELL_DOOR_KEY} and {@code ItemId.METAL_KEY}. */
    static final int CELL_DOOR_KEY = 1098;
    static final int METAL_KEY = 1021;
    /** {@code Quests.TOURIST_TRAP}. */
    static final int TOURIST_TRAP = 43;
    static final String CELL_DOOR_KEY_TAKEN = "The guards find the cell door key and remove it!";
    static final String METAL_KEY_TAKEN = "The guards find the main gate key and remove it!";

    private GuardScene() {}

    /**
     * The first name of {@code prefix} and a number whose draws from {@code plugin} (the class after the plugin root, its
     * dispatch stream: Registry's {@code plugin:<class>}, owned by the player), under {@link ContentLiveWorld}'s boot seed
     * of 1, {@code draws} accepts.
     */
    static String named(String prefix, String plugin, Predicate<Stream> draws) {
        for (int i = 0; ; i++) {
            String name = prefix + i;
            if (draws.test(Streams.seeded(1).stream("plugin:" + plugin, Logins.usernameToHash(name)))) {
                return name;
            }
        }
    }

    /** The search's draws, both keys held: the cell door key taken on 0 of 0 to 5, then the main gate key on 0 of 0 to 3. */
    static boolean takes(Stream s, boolean cellDoorKey, boolean metalKey) {
        return (s.nextInt(6) == 0) == cellDoorKey && (s.nextInt(4) == 0) == metalKey;
    }

    static void bothKeys(fastrsc.server.model.player.Player p) {
        p.inventory.clear();
        p.inventory.add(new Item(CELL_DOOR_KEY, 1, false, false));
        p.inventory.add(new Item(METAL_KEY, 1, false, false));
    }

    static boolean holds(ContentLiveWorld live, String name, int id) throws Exception {
        return live.of(name, p -> p.inventory.stream().anyMatch(i -> i.id == id));
    }

    /** The tick in which {@code check} first holds, polled between ticks. */
    static long tickWhen(ContentLiveWorld live, ContentLiveWorld.Check check, String what) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!check.holds()) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("timed out waiting: " + what);
            }
            Thread.sleep(5);
        }
        return live.call(GameWorld::tick);
    }

    /** The tick in which {@code text} first reaches the client. */
    static long tickOf(ContentLiveWorld live, ContentLiveWorld.Client client, String text) throws Exception {
        try {
            return tickWhen(live, () -> client.text().contains(text), text);
        } catch (AssertionError e) {
            throw new AssertionError(e.getMessage() + "; the client was sent: " + printable(client.text()), e);
        }
    }

    /** The text's printable runs, for a failure's message. */
    static String printable(String text) {
        return String.join(" | ", java.util.Arrays.stream(text.split("[^\\x20-\\x7e]+")).filter(t -> t.length() > 3).toList());
    }

    /** The tick in which the named player is first at {@code x},{@code y}. */
    static long tickAt(ContentLiveWorld live, String name, int x, int y) throws Exception {
        return tickWhen(live, () -> Boolean.TRUE.equals(live.of(name, p -> p.x == x && p.y == y)), "at " + x + "," + y);
    }
}
