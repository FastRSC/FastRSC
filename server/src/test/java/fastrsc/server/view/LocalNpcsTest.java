package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.model.Npc;
import fastrsc.world.defs.NpcDef;
import fastrsc.world.spawn.NpcLoc;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** The local NPCs against upstream's {@code LinkedHashSet<Npc>}, under the view's own pattern of use. */
class LocalNpcsTest {

    private static final NpcDef DEF = new NpcDef("n", "", false, 1, true, false, 0, 0, 0, "", "", 1, 1, 0, 1, 0, 0, List.of(), 1, 1,
            0, 0, 0, 0, 0, 0);

    private static Npc npc(int index) {
        return new Npc(index, new NpcLoc(0, 0, 0, 0, 0, 0, 0), DEF, new int[18]);
    }

    private static List<Npc> listed(LocalNpcs local) {
        List<Npc> out = new ArrayList<>();
        local.forEach(out::add);
        return out;
    }

    /**
     * Each round as a view update goes: the entries walked in order, some removed once, a few twice (which fails at the
     * second as the iterator's second remove does, the walk then ended), then NPCs added up to 255 that are not in it,
     * NPCs sharing indices among them; order, size and membership agree after every round.
     */
    @Test
    void agrees_with_a_linked_hash_set() {
        Random r = new Random(5);
        List<Npc> pool = new ArrayList<>();
        for (int i = 0; i < 600; i++) {
            pool.add(npc(r.nextInt(8) == 0 ? 0 : i));
        }
        LocalNpcs local = new LocalNpcs();
        LinkedHashSet<Npc> upstream = new LinkedHashSet<>();
        for (int round = 0; round < 20_000; round++) {
            local.compact();
            Iterator<Npc> it = upstream.iterator();
            int i = 0;
            boolean failed = false;
            for (int size = local.size(); i < size; i++) {
                Npc n = local.get(i);
                assertEquals(it.next(), n, "round " + round);
                int roll = r.nextInt(100);
                if (roll < 15) {
                    local.remove(i);
                    it.remove();
                } else if (roll == 15) {
                    local.remove(i);
                    it.remove();
                    int at = i;
                    assertThrows(IllegalStateException.class, () -> local.remove(at));
                    assertThrows(IllegalStateException.class, it::remove);
                    failed = true;
                    break;
                }
            }
            if (!failed) {
                assertEquals(it.hasNext(), false);
            }
            local.compact();
            assertEquals(new ArrayList<>(upstream), listed(local), "round " + round);
            for (int k = r.nextInt(30); k > 0 && local.size() < 255; k--) {
                Npc n = pool.get(r.nextInt(pool.size()));
                assertEquals(upstream.contains(n), local.contains(n), "round " + round);
                if (!upstream.contains(n)) {
                    upstream.add(n);
                    local.add(n);
                }
            }
            assertEquals(upstream.size(), local.size());
            assertEquals(new ArrayList<>(upstream), listed(local), "round " + round);
            for (Npc n : pool) {
                assertEquals(upstream.contains(n), local.contains(n), "round " + round);
            }
        }
    }
}
