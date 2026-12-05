package fastrsc.server.model.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * An {@link ItemList}'s writes: unchanged between two reads only if every item it holds, and each one's fields, are as
 * they were, whatever changed it, an item shared between lists or held twice in one included.
 */
class ItemListTest {

    private static final int LISTS = 3;

    /** Each list's id, amount and flags by slot, as the world feed copies them. */
    private static List<Integer> image(ItemList l) {
        List<Integer> out = new ArrayList<>();
        for (Item it : l) {
            out.add(System.identityHashCode(it));
            out.add(it.id);
            out.add(it.amount);
            out.add((it.noted ? 1 : 0) | (it.wielded ? 2 : 0));
        }
        return out;
    }

    @Test
    void anUnchangedCountMeansUnchangedItemsOverALongRandomRun() {
        for (long seed = 1; seed <= 40; seed++) {
            run(seed, 20_000);
        }
    }

    private static void run(long seed, int steps) {
        Random rnd = new Random(seed);
        ItemList[] lists = new ItemList[LISTS];
        long[] seen = new long[LISTS];
        List<List<Integer>> images = new ArrayList<>();
        for (int k = 0; k < LISTS; k++) {
            lists[k] = new ItemList();
            seen[k] = lists[k].writes();
            images.add(image(lists[k]));
        }
        List<Item> pool = new ArrayList<>();
        int unchanged = 0;
        for (int step = 0; step < steps; step++) {
            ItemList l = lists[rnd.nextInt(LISTS)];
            int n = l.size();
            switch (rnd.nextInt(16)) {
                case 0, 1 -> l.add(rnd.nextInt(n + 1), pick(rnd, pool, lists));
                case 2 -> {
                    if (n > 0) {
                        var _ = l.remove(rnd.nextInt(n));
                    }
                }
                case 3 -> {
                    if (n > 0) {
                        var _ = l.set(rnd.nextInt(n), pick(rnd, pool, lists));
                    }
                }
                case 4 -> {
                    if (n > 1) {
                        int a = rnd.nextInt(n);
                        int b = rnd.nextInt(n);
                        Item x = l.get(a);
                        Item y = l.get(b);
                        var _ = l.set(a, y);
                        var _ = l.set(b, x);
                    }
                }
                case 5 -> l.sort(Comparator.comparingInt((Item it) -> it.id).thenComparingInt(it -> it.amount));
                case 6 -> {
                    int id = rnd.nextInt(6);
                    var _ = l.removeIf(it -> it.id == id);
                }
                case 7 -> {
                    if (n > 0) {
                        int a = rnd.nextInt(n);
                        l.subList(a, a + rnd.nextInt(n - a + 1)).clear();
                    }
                }
                case 8 -> {
                    for (Iterator<Item> i = l.iterator(); i.hasNext();) {
                        if (i.next().amount % 3 == 0) {
                            i.remove();
                        }
                    }
                }
                case 9 -> {
                    for (ListIterator<Item> i = l.listIterator(); i.hasNext();) {
                        Item it = i.next();
                        if (rnd.nextInt(4) == 0) {
                            i.set(pick(rnd, pool, lists));
                        } else if (rnd.nextInt(8) == 0) {
                            i.add(it);
                        }
                    }
                }
                case 10 -> {
                    if (rnd.nextInt(8) == 0) {
                        l.clear();
                    }
                }
                case 11 -> {
                    var _ = l.addAll(List.of(pick(rnd, pool, lists), pick(rnd, pool, lists)));
                }
                default -> {
                    if (!pool.isEmpty()) {
                        Item it = pool.get(rnd.nextInt(pool.size()));
                        switch (rnd.nextInt(4)) {
                            case 0 -> it.setId(rnd.nextInt(6));
                            case 1 -> it.setAmount(it.amount + 1 - rnd.nextInt(3));
                            case 2 -> it.setNoted(!it.noted);
                            default -> it.setWielded(!it.wielded);
                        }
                    }
                }
            }
            for (int k = 0; k < LISTS; k++) {
                long w = lists[k].writes();
                List<Integer> now = image(lists[k]);
                if (w == seen[k]) {
                    assertEquals(images.get(k), now, "seed " + seed + " step " + step + ": list " + k + " changed uncounted");
                    unchanged++;
                }
                seen[k] = w;
                images.set(k, now);
            }
        }
        assertNotEquals(0, unchanged, "some reads found a list unchanged");
    }

    /** A new item, one some list holds, or a loose one from before. */
    private static Item pick(Random rnd, List<Item> pool, ItemList[] lists) {
        int r = rnd.nextInt(10);
        if (r < 4 || pool.isEmpty()) {
            Item it = new Item(rnd.nextInt(6), rnd.nextInt(5), rnd.nextBoolean(), false);
            pool.add(it);
            return it;
        }
        if (r < 6) {
            ItemList l = lists[rnd.nextInt(lists.length)];
            if (!l.isEmpty()) {
                return l.get(rnd.nextInt(l.size()));
            }
        }
        return pool.get(rnd.nextInt(pool.size()));
    }

    @Test
    void aSwapInOneListKeepsItsItemsCounted() {
        ItemList l = new ItemList();
        Item a = new Item(1, 1, false, false);
        Item b = new Item(2, 1, false, false);
        l.add(a);
        l.add(b);
        var _ = l.set(0, b);
        var _ = l.set(1, a);
        long w = l.writes();
        assertEquals(w, l.writes(), "unchanged, read twice");
        a.setAmount(5);
        assertNotEquals(w, l.writes(), "a write of an item it holds counts");
    }

    @Test
    void anItemTwoListsHoldCountsInBothUntilEachEmpties() {
        ItemList inventory = new ItemList();
        ItemList bank = new ItemList();
        Item coins = new Item(10, 5, false, false);
        inventory.add(coins);
        bank.add(coins);
        assertNotEquals(inventory.writes(), inventory.writes(), "the inventory reads changed while it shares");
        assertNotEquals(bank.writes(), bank.writes(), "the bank too");
        bank.clear();
        long w = bank.writes();
        assertEquals(w, bank.writes(), "an emptied list counts again");
        assertNotEquals(inventory.writes(), inventory.writes(), "the inventory still shares until it empties");
        inventory.clear();
        inventory.add(coins);
        w = inventory.writes();
        assertEquals(w, inventory.writes());
        coins.setAmount(6);
        assertNotEquals(w, inventory.writes(), "the item counts where it is held");
        assertEquals(List.of(coins), Arrays.asList(inventory.toArray(new Item[0])));
    }
}
