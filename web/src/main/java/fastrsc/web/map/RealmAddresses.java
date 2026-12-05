package fastrsc.web.map;

import java.util.List;
import java.util.NoSuchElementException;

/** Every realm's {@link RealmAddress}, in the settings' order. */
record RealmAddresses(List<RealmAddress> all) {

    RealmAddresses {
        all = List.copyOf(all);
    }

    RealmAddress of(String key) {
        for (RealmAddress a : all) {
            if (a.key().equals(key)) {
                return a;
            }
        }
        throw new NoSuchElementException("no realm " + key);
    }
}
