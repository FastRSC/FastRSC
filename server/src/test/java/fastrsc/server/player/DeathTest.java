package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.player.Item;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.IntFunction;
import org.junit.jupiter.api.Test;

/** {@code Inventory.dropOnDeath}'s ordering and kept count (Inventory.java:423-489). */
class DeathTest {

    private static final Map<Integer, ItemDef> DEFS = new HashMap<>();
    private static final IntFunction<ItemDef> DEFS_OF = DEFS::get;

    private static void def(int id, int price, boolean stackable) {
        DEFS.put(id, new ItemDef(List.of(), "", "item " + id, false, false, stackable, false, false, 0, 0, price, id, 0, 0, 0,
                0, 0, 0, 0, 0, true));
    }

    static {
        def(10, 15, true);     // coins
        def(81, 15000, false); // rune 2h
        def(112, 100, false);  // a cheap item
        def(113, 100, false);  // another at the same price
        def(400, 30000, false); // rune plate
        def(401, 64000, false);
        def(33, 20, true);     // runes
    }

    private static Item item(int id, int amount, boolean noted) {
        return new Item(id, amount, noted, false);
    }

    private static List<Integer> ids(List<Item> l) {
        List<Integer> out = new ArrayList<>();
        for (Item i : l) {
            out.add(i.id);
        }
        return out;
    }

    @Test
    void the_list_runs_by_price_high_to_low_with_stacks_and_notes_last() {
        List<Item> inv = List.of(item(10, 500, false), item(112, 1, false), item(81, 1, false), item(400, 1, true), item(401, 1, false));
        assertEquals(List.of(401, 81, 112, 10, 400), ids(Death.deathList(new Item[0], inv, DEFS_OF)));
    }

    @Test
    void a_price_tie_sorts_by_id_then_amount_and_keeps_worn_items_first() {
        Item worn = item(113, 1, false);
        Item carried113 = item(113, 1, false);
        List<Item> inv = List.of(carried113, item(112, 1, false));
        List<Item> all = Death.deathList(new Item[] {null, worn}, inv, DEFS_OF);
        assertEquals(List.of(112, 113, 113), ids(all));
        assertEquals(worn, all.get(1));
        assertEquals(carried113, all.get(2));
        List<Item> stacks = Death.deathList(new Item[0], List.of(item(33, 9, false), item(10, 5, false), item(33, 2, false)), DEFS_OF);
        assertEquals(List.of(5, 2, 9), stacks.stream().map(i -> i.amount).toList());
    }

    @Test
    void three_are_kept_unless_a_stack_comes_first_and_protect_items_keeps_a_fourth() {
        List<Item> four = Death.deathList(new Item[0], List.of(item(401, 1, false), item(400, 1, false), item(81, 1, false),
                item(112, 1, false), item(10, 3, false)), DEFS_OF);
        assertEquals(3, Death.keptCount(four, true, false, DEFS_OF));
        assertEquals(4, Death.keptCount(four, true, true, DEFS_OF));
        assertEquals(0, Death.keptCount(four, false, false, DEFS_OF));
        assertEquals(1, Death.keptCount(four, false, true, DEFS_OF));
        List<Item> oneThenCoins = Death.deathList(new Item[0], List.of(item(401, 1, false), item(10, 3, false)), DEFS_OF);
        assertEquals(1, Death.keptCount(oneThenCoins, true, false, DEFS_OF));
        assertEquals(1, Death.keptCount(oneThenCoins, true, true, DEFS_OF));
    }

    /** DeathLog.java:42-58, Player.java:2991-2993: the killer's {@code toString}, the tile, the items with their last comma. */
    @Test
    void the_death_log_names_the_killer_the_tile_and_each_item_dropped() {
        fastrsc.server.model.player.Player dead = new fastrsc.server.model.player.Player("Victim", 7, 18, 0);
        dead.x = 121;
        dead.y = 648;
        fastrsc.server.model.player.Player killer = new fastrsc.server.model.player.Player("Slayer", 8, 18, 0);
        killer.index = 4;
        killer.x = 120;
        killer.y = 649;
        Death.DeathLog log = new Death.DeathLog(dead, killer, true);
        log.dropped(10, "Coins", 1234567);
        log.dropped(81, "Rune 2-handed Sword", 1);
        assertEquals("Victim was killed (duel:true) by [Player:4:Slayer @ (120, 649)] on (121, 648) and dropped "
                + "([id:10] Coins x 1,234,567),([id:81] Rune 2-handed Sword x 1),", log.message());
        assertEquals("Victim was killed (duel:false) by null on (121, 648) and dropped Nothing", new Death.DeathLog(dead, null, false).message());
    }

    @Test
    void a_note_of_an_unstackable_item_at_the_end_is_kept_like_any_other() {
        List<Item> all = Death.deathList(new Item[0], List.of(item(401, 1, false), item(81, 20, true)), DEFS_OF);
        assertEquals(List.of(401, 81), ids(all));
        assertEquals(2, Death.keptCount(all, true, false, DEFS_OF));
    }
}
