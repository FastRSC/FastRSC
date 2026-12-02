package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** {@code Bank.swap} and {@code Bank.insert}, which the inventory's share (Bank.java:314-393, Inventory.java:347-421). */
class ContainerMoveTest {

    private static List<Item> items(int... ids) {
        List<Item> out = new ArrayList<>();
        for (int id : ids) {
            out.add(new Item(id, 1, false, false));
        }
        return out;
    }

    private static List<Integer> ids(List<Item> list) {
        return list.stream().map(i -> i.id).toList();
    }

    @Test
    void a_swap_trades_two_slots_in_range() {
        List<Item> l = items(1, 2, 3);
        assertTrue(Items.swap(l, 0, 2));
        assertEquals(List.of(3, 2, 1), ids(l));
        assertFalse(Items.swap(l, 1, 1));
        assertFalse(Items.swap(l, 1, 3));
        assertFalse(Items.swap(l, -1, 0));
    }

    @Test
    void an_insert_forward_shifts_the_items_between_back_one() {
        List<Item> l = items(1, 2, 3, 4, 5);
        assertTrue(Items.insert(l, 1, 3));
        assertEquals(List.of(1, 3, 4, 2, 5), ids(l));
    }

    @Test
    void an_insert_backward_shifts_the_items_between_on_one() {
        List<Item> l = items(1, 2, 3, 4, 5);
        assertTrue(Items.insert(l, 4, 1));
        assertEquals(List.of(1, 5, 2, 3, 4), ids(l));
        assertFalse(Items.insert(l, 2, 2));
        assertFalse(Items.insert(l, 0, 5));
    }
}
