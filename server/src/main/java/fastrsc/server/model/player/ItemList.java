package fastrsc.server.model.player;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Objects;
import java.util.RandomAccess;

/**
 * A player's inventory or bank: a list of items that counts every change to what it holds, so a reader that copied it
 * can tell it is unchanged without reading an item. {@link AbstractList} takes every structural change, its sub-lists,
 * iterators, sorts and bulk operations included, through {@link #set}, {@link #add(int, Item)}, {@link #remove(int)} and
 * {@link #clear}, which count it. An item's own fields change only through {@link Item}'s setters
 * ({@code ItemWritesTest} holds every write of them there), which count the change in the one list that holds the item.
 * An item taken by a list while another holds it leaves the setter one list to count in, so both lists count themselves
 * changed at every read until they are emptied. Iteration fails fast on a change made meanwhile, as {@code ArrayList}'s
 * does. Game thread, or the thread that loads the player before its join.
 */
public final class ItemList extends AbstractList<Item> implements RandomAccess {

    private Item[] items = new Item[16];
    private int size;
    private long writes;
    /** It holds an item another list held at once, whose writes the item may count in that list only. */
    private boolean shared;

    /** How many changes the list and its items have had: equal at two reads, nothing in it changed between them. */
    public long writes() {
        return shared ? ++writes : writes;
    }

    void wrote() {
        writes++;
    }

    @Override
    public Item get(int index) {
        Objects.checkIndex(index, size);
        return items[index];
    }

    @Override
    public int size() {
        return size;
    }

    @Override
    public Item set(int index, Item item) {
        Objects.checkIndex(index, size);
        Item old = items[index];
        take(item);
        items[index] = item;
        release(old);
        writes++;
        return old;
    }

    @Override
    public void add(int index, Item item) {
        Objects.checkIndex(index, size + 1);
        if (size == items.length) {
            items = Arrays.copyOf(items, size * 2);
        }
        System.arraycopy(items, index, items, index + 1, size - index);
        take(item);
        items[index] = item;
        size++;
        modCount++;
        writes++;
    }

    @Override
    public Item remove(int index) {
        Objects.checkIndex(index, size);
        Item old = items[index];
        System.arraycopy(items, index + 1, items, index, size - index - 1);
        items[--size] = null;
        release(old);
        modCount++;
        writes++;
        return old;
    }

    @Override
    public void clear() {
        if (size == 0) {
            return;
        }
        for (int k = 0; k < size; k++) {
            release(items[k]);
            items[k] = null;
        }
        size = 0;
        shared = false;
        modCount++;
        writes++;
    }

    private void take(Item item) {
        if (item == null) {
            return;
        }
        if (item.held > 0 && item.list != this) {
            shared = true;
            if (item.list != null) {
                item.list.shared = true;
            }
        }
        item.list = this;
        item.held++;
    }

    private void release(Item item) {
        if (item != null && --item.held == 0) {
            item.list = null;
        }
        if (size == 0) {
            shared = false;
        }
    }
}
