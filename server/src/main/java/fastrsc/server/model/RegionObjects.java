package fastrsc.server.model;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

/**
 * A region's scenery and boundaries in registration order, read only: they change only through {@link SceneryChanges}.
 * A final class over the region's own list, so a read in the view's scans costs what the list's does.
 */
public final class RegionObjects implements Iterable<WorldObject> {

    static final RegionObjects NONE = new RegionObjects(new ArrayList<>(0));

    private final ArrayList<WorldObject> list;

    RegionObjects(ArrayList<WorldObject> list) {
        this.list = list;
    }

    public int size() {
        return list.size();
    }

    public boolean isEmpty() {
        return list.isEmpty();
    }

    public WorldObject get(int i) {
        return list.get(i);
    }

    /** The list's own iterator, which fails on a change made while it runs, with no {@code remove}. */
    @Override
    public Iterator<WorldObject> iterator() {
        Iterator<WorldObject> it = list.iterator();
        return new Iterator<>() {
            @Override
            public boolean hasNext() {
                return it.hasNext();
            }

            @Override
            public WorldObject next() {
                return it.next();
            }
        };
    }

    /** A copy, in order. */
    public List<WorldObject> toList() {
        return List.copyOf(list);
    }

    /** The region's list itself, for {@link Regions} to change for {@link SceneryChanges}. */
    ArrayList<WorldObject> changeable() {
        return list;
    }
}
