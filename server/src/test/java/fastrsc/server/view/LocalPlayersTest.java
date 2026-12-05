package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The local players against upstream's {@code LinkedHashSet<Player>} and its {@code HashMap<Long, Integer>} of known
 * appearances, under the view's own pattern of use.
 */
class LocalPlayersTest {

    private static int made;

    private static Player player(int index) {
        Player p = new Player("p" + made, 1_000_003L * made++, 18, 14);
        p.index = index;
        return p;
    }

    /** {@code Player.requiresAppearanceUpdateFor} as upstream has it on its map (Player.java:669-681). */
    private static boolean upstreamRequires(Map<Long, Integer> known, Player p) {
        Integer was = known.put(p.usernameHash, p.appearanceId);
        return was == null || was != p.appearanceId;
    }

    /**
     * Each round as a view update goes: some players leave and others take their indices, a sweep drops every one gone
     * and some others (forgetting their appearances), players are added up to 255, then every entry's appearance is
     * checked; order, size, membership (of the gone players too) and the answers agree.
     */
    @Test
    void the_local_players_answer_as_a_linked_hash_set_and_its_map_do() {
        Random random = new Random(11);
        Player[] world = new Player[400];
        for (int i = 0; i < world.length; i++) {
            world[i] = player(i);
        }
        List<Player> gone = new ArrayList<>();
        LinkedHashSet<Player> want = new LinkedHashSet<>();
        Map<Long, Integer> wantKnown = new HashMap<>();
        LocalPlayers got = new LocalPlayers();
        for (int round = 0; round < 50_000; round++) {
            for (int n = random.nextInt(4); n > 0; n--) {
                int i = random.nextInt(world.length);
                gone.add(world[i]);
                world[i] = player(i);
            }
            for (int n = random.nextInt(20); n > 0; n--) {
                world[random.nextInt(world.length)].appearanceId++;
            }
            int dropRate = 1 + random.nextInt(8);
            int size = got.size();
            Iterator<Player> it = want.iterator();
            for (int i = 0; i < size; i++) {
                Player p = got.get(i);
                assertEquals(it.next(), p, "round " + round + " entry " + i);
                if (gone.contains(p) || random.nextInt(dropRate) == 0) {
                    it.remove();
                    wantKnown.remove(p.usernameHash);
                    got.drop(i);
                }
            }
            got.compact();
            assertEquals(want.size(), got.size(), "round " + round);
            for (int n = random.nextInt(60); n > 0 && want.size() < LocalPlayers.CAPACITY; n--) {
                Player p = world[random.nextInt(world.length)];
                assertEquals(want.contains(p), got.contains(p), "round " + round);
                if (!want.contains(p)) {
                    want.add(p);
                    got.add(p);
                }
            }
            for (Player p : gone) {
                assertEquals(want.contains(p), got.contains(p), "round " + round + ", one gone");
            }
            List<Player> order = new ArrayList<>();
            got.forEach(order::add);
            assertEquals(new ArrayList<>(want), order, "round " + round);
            for (int i = 0; i < got.size(); i++) {
                Player p = got.get(i);
                assertEquals(upstreamRequires(wantKnown, p), got.appearanceChanged(i, p.appearanceId), "round " + round + " entry " + i);
            }
            if (gone.size() > 64) {
                gone.subList(0, 32).clear();
            }
        }
    }

    @Test
    void a_second_player_at_an_index_in_the_set_is_refused() {
        LocalPlayers local = new LocalPlayers();
        local.add(player(7));
        assertThrows(IllegalStateException.class, () -> local.add(player(7)));
    }
}
