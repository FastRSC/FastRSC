package fastrsc.world.reference;

import static fastrsc.world.reference.ReferenceWorld.call;
import static fastrsc.world.reference.ReferenceWorld.get;

import fastrsc.world.drops.DropTable;
import fastrsc.world.drops.NpcDrops;
import fastrsc.world.drops.NpcDropsFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;

/**
 * The reference's {@code World.npcDrops} after its boot, read by reflection into fastrsc's model: every
 * table it reaches, shared as the reference shares them, entries and accessors in their list order, the
 * total weight as each table holds it, and bad-luck mitigation's modifiers in their {@code HashMap}'s
 * iteration order.
 */
final class ReferenceDrops {

    private final Map<Object, DropTable> made = new IdentityHashMap<>();
    private final Set<Object> making = Collections.newSetFromMap(new IdentityHashMap<>());

    private ReferenceDrops() {}

    static NpcDrops read(ReferenceWorld ref) {
        return new ReferenceDrops().drops(get(ref.world(), "npcDrops"));
    }

    private NpcDrops drops(Object d) {
        Map<Integer, DropTable> tables = new HashMap<>();
        for (Map.Entry<?, ?> e : ((Map<?, ?>) get(d, "npcDrops")).entrySet()) {
            tables.put((Integer) e.getKey(), table(e.getValue()));
        }
        Object badLuck = get(d, "badLuckMitigation");
        NpcDrops.BadLuck bl = null;
        if (badLuck != null) {
            Map<String, List<int[]>> modifiers = new LinkedHashMap<>();
            for (Map.Entry<?, ?> e : ((Map<?, ?>) get(badLuck, "mitigationTable")).entrySet()) {
                List<int[]> entries = new ArrayList<>();
                for (Map.Entry<?, ?> m : ((Map<?, ?>) e.getValue()).entrySet()) {
                    entries.add(new int[] {(Integer) m.getKey(), (Integer) m.getValue()});
                }
                modifiers.put((String) e.getKey(), List.copyOf(entries));
            }
            bl = new NpcDrops.BadLuck(Collections.unmodifiableMap(modifiers));
        }
        return new NpcDrops(Collections.unmodifiableMap(tables), ids(get(d, "bonelessNpcs")), ids(get(d, "batBonedNpcs")),
                ids(get(d, "bigBoneNpcs")), ids(get(d, "dragonNpcs")), ids(get(d, "ashesNpcs")), table(get(d, "herbDropTable")),
                table(get(d, "megaRareDropTable")), table(get(d, "rareDropTable")), table(get(d, "ultraRareDropTable")),
                table(get(d, "runeDropTable")), table(get(d, "dragonDropTable")), table(get(d, "arrowsRunesDropTable")),
                table(get(d, "kbdTableCustom")), bl);
    }

    private static Set<Integer> ids(Object set) {
        Set<Integer> out = new TreeSet<>();
        for (Object o : (Set<?>) set) {
            out.add((Integer) o);
        }
        return Collections.unmodifiableSet(out);
    }

    /** A reference {@code DropTable} as fastrsc's, made once per reference object; the tables it refers to first. */
    private DropTable table(Object t) {
        if (t == null) {
            return null;
        }
        DropTable done = made.get(t);
        if (done != null) {
            return done;
        }
        if (!making.add(t)) {
            throw new IllegalStateException("a drop table that reaches itself: " + get(t, "description"));
        }
        List<DropTable.Drop> drops = new ArrayList<>();
        for (Object e : (List<?>) get(t, "drops")) {
            String type = call(get(e, "type"), "name").toString();
            DropTable.Kind kind = DropTable.Kind.valueOf(type);
            DropTable sub = kind == DropTable.Kind.TABLE ? table(get(e, "table")) : null;
            if (kind != DropTable.Kind.TABLE && get(e, "table") != null) {
                throw new IllegalStateException("a " + kind + " drop that names a table");
            }
            drops.add(new DropTable.Drop(kind, (Integer) get(e, "id"), (Integer) get(e, "amount"), (Integer) get(e, "weight"),
                    (Boolean) get(e, "noted"), sub));
        }
        List<DropTable.Accessor> accessors = new ArrayList<>();
        for (Object a : (List<?>) get(t, "accessors")) {
            accessors.add(new DropTable.Accessor((Integer) get(a, "id"), (Integer) get(a, "numerator"), (Integer) get(a, "denominator")));
        }
        DropTable out = NpcDropsFormat.table((String) get(t, "description"), (String) get(t, "dropTableId"), (Boolean) get(t, "rare"),
                (Integer) get(t, "totalWeight"), drops, accessors);
        NpcDropsFormat.seal(out);
        making.remove(t);
        made.put(t, out);
        return out;
    }
}
