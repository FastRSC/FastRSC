package openrsc.bot.api;

import java.util.AbstractList;
import java.util.List;
import java.util.Objects;
import java.util.RandomAccess;

public final class MutableGroundItems {

    private final ChunkMap<List<GroundItem>> items = new ChunkMap<>(1);

    void add(int id, int x, int z, boolean noted) {
        List<GroundItem> here = items.get(x, z, 0);
        if (here == null) {
            items.put(x, z, 0, Pile.of(new GroundItem(id, x, z, noted)));
            return;
        }
        items.put(x, z, 0, ((Pile) here).plus(((Pile) here).equalNear(id, x, z, noted)));
    }

    boolean remove(int id, int x, int z) {
        List<GroundItem> here = items.get(x, z, 0);
        if (here == null) {
            return false;
        }
        for (int i = 0; i < here.size(); i++) {
            if (here.get(i).id() == id) {
                if (here.size() == 1) {
                    items.remove(x, z, 0);
                } else {
                    items.put(x, z, 0, ((Pile) here).minus(i));
                }
                return true;
            }
        }
        return false;
    }

    void clearAt(int x, int z) {
        items.remove(x, z, 0);
    }

    int clearChunk(int cx, int cz) {
        int n = 0;
        for (List<GroundItem> here : items.clearChunk(cx, cz)) {
            n += here.size();
        }
        return n;
    }

    ChunkMap.Frozen<List<GroundItem>> freeze() {
        return items.freeze();
    }

    /**
     * One tile's items in arrival order: an unmodifiable list over slots {@code [start, start + size)} of an array
     * that later piles of the same tile may share. Only the pile ending at the last slot written may append, and
     * dropping the first item only moves the start, so a slot a pile can read is never written again and a frozen
     * pile never changes.
     */
    static final class Pile extends AbstractList<GroundItem> implements RandomAccess {
        private static final int REUSE_SCAN = 4;
        private final Slots slots;
        private final int start;
        private final int size;

        private static final class Slots {
            final GroundItem[] items;
            int written;

            Slots(GroundItem[] items, int written) {
                this.items = items;
                this.written = written;
            }
        }

        private Pile(Slots slots, int start, int size) {
            this.slots = slots;
            this.start = start;
            this.size = size;
        }

        static Pile of(GroundItem item) {
            return new Pile(new Slots(new GroundItem[] {item}, 1), 0, 1);
        }

        Pile plus(GroundItem item) {
            Slots s = slots;
            int end = start + size;
            if (s.written == end && end < s.items.length) {
                s.items[end] = item;
                s.written = end + 1;
                return new Pile(s, start, size + 1);
            }
            GroundItem[] grown = new GroundItem[Math.max(4, size * 2)];
            System.arraycopy(s.items, start, grown, 0, size);
            grown[size] = item;
            return new Pile(new Slots(grown, size + 1), 0, size + 1);
        }

        /**
         * An item equal to {@code (id, x, z, noted)}, this tile's: one of the last few held when there is one, so
         * a tile items are dropped on again and again holds one item many times rather than many equal items.
         */
        GroundItem equalNear(int id, int x, int z, boolean noted) {
            for (int i = size - 1; i >= Math.max(0, size - REUSE_SCAN); i--) {
                GroundItem held = slots.items[start + i];
                if (held.id() == id && held.noted() == noted && held.x() == x && held.z() == z) {
                    return held;
                }
            }
            return new GroundItem(id, x, z, noted);
        }

        Pile minus(int index) {
            Objects.checkIndex(index, size);
            if (index == 0) {
                return new Pile(slots, start + 1, size - 1);
            }
            GroundItem[] kept = new GroundItem[size - 1 + (size >> 2)];
            System.arraycopy(slots.items, start, kept, 0, index);
            System.arraycopy(slots.items, start + index + 1, kept, index, size - index - 1);
            return new Pile(new Slots(kept, size - 1), 0, size - 1);
        }

        @Override
        public GroundItem get(int index) {
            Objects.checkIndex(index, size);
            return slots.items[start + index];
        }

        @Override
        public int size() {
            return size;
        }
    }
}
