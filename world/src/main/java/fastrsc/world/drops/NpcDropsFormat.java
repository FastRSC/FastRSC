package fastrsc.world.drops;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The committed drop-table resource, {@code npc-drops.tsv}: one section per pair of
 * {@code want_openpk_points} and {@code want_custom_quests}, each the whole of {@code NpcDrops} after
 * {@code load()}. Tab-separated lines; {@code #} starts a comment line.
 *
 * <pre>
 * variant  openpk  customQuests
 * table    index  rare  totalWeight  dropTableId  description
 * nothing  weight                       (the entries of the table above, in order)
 * item     id  amount  weight  noted
 * sub      index  weight
 * accessor npcId  numerator  denominator
 * npc      npcId  index
 * boneless | batBoned | bigBoned | dragons | ashes   ids, comma-separated, ascending
 * shared   name  index (-1 for none)
 * badluck  key  bound:modifier,...       (in iteration order)
 * end
 * </pre>
 *
 * Tables are numbered in the order {@link #write} first meets them: the shared tables, then each NPC's
 * by ascending id, each table before the tables it refers to. Two equal sets of tables therefore write
 * the same text, which is what the differential test compares.
 */
public final class NpcDropsFormat {

    static final String RESOURCE = "npc-drops.tsv";
    static final List<String> SHARED = List.of("herb", "megaRare", "rare", "ultraRare", "rune", "dragon", "arrowsRunes", "kbdCustom");

    private static Map<String, NpcDrops> variants;

    private NpcDropsFormat() {}

    static synchronized NpcDrops variant(boolean openpk, boolean customQuests) {
        if (variants == null) {
            try (InputStream in = NpcDropsFormat.class.getResourceAsStream(RESOURCE)) {
                if (in == null) {
                    throw new IllegalStateException("no resource " + RESOURCE);
                }
                variants = read(new String(in.readAllBytes(), StandardCharsets.UTF_8));
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
        NpcDrops d = variants.get(key(openpk, customQuests));
        if (d == null) {
            throw new IllegalStateException(RESOURCE + " has no section for want_openpk_points " + openpk
                    + ", want_custom_quests " + customQuests);
        }
        return d;
    }

    static String key(boolean openpk, boolean customQuests) {
        return openpk + "\t" + customQuests;
    }

    /** One variant's section, its {@code variant} line through its {@code end}. */
    public static String write(boolean openpk, boolean customQuests, NpcDrops d) {
        Map<DropTable, Integer> index = new IdentityHashMap<>();
        List<DropTable> order = new ArrayList<>();
        for (DropTable t : shared(d)) {
            number(t, index, order);
        }
        for (int npc : new TreeSet<>(d.tables().keySet())) {
            number(d.tables().get(npc), index, order);
        }
        StringBuilder b = new StringBuilder();
        b.append("variant\t").append(key(openpk, customQuests)).append('\n');
        for (DropTable t : order) {
            if (t.description().contains("\t") || t.description().contains("\n") || t.dropTableId().contains("\t")) {
                throw new IllegalArgumentException("a tab or line break in " + t);
            }
            b.append("table\t").append(index.get(t)).append('\t').append(t.rare()).append('\t').append(t.totalWeight()).append('\t')
                    .append(t.dropTableId()).append('\t').append(t.description()).append('\n');
            for (DropTable.Drop e : t.drops()) {
                switch (e.kind()) {
                    case NOTHING -> {
                        if (e.id() != -1 || e.amount() != 0 || e.noted()) {
                            throw new IllegalArgumentException("an empty drop with an item: " + e);
                        }
                        b.append("nothing\t").append(e.weight()).append('\n');
                    }
                    case ITEM -> b.append("item\t").append(e.id()).append('\t').append(e.amount()).append('\t').append(e.weight())
                            .append('\t').append(e.noted()).append('\n');
                    case TABLE -> b.append("sub\t").append(index.get(e.table())).append('\t').append(e.weight()).append('\n');
                }
            }
            for (DropTable.Accessor a : t.accessors()) {
                b.append("accessor\t").append(a.npcId()).append('\t').append(a.numerator()).append('\t').append(a.denominator())
                        .append('\n');
            }
        }
        for (Map.Entry<Integer, DropTable> e : new TreeMap<>(d.tables()).entrySet()) {
            b.append("npc\t").append(e.getKey()).append('\t').append(index.get(e.getValue())).append('\n');
        }
        set(b, "boneless", d.boneless());
        set(b, "batBoned", d.batBoned());
        set(b, "bigBoned", d.bigBoned());
        set(b, "dragons", d.dragons());
        set(b, "ashes", d.ashes());
        List<DropTable> shared = shared(d);
        for (int i = 0; i < SHARED.size(); i++) {
            DropTable t = shared.get(i);
            b.append("shared\t").append(SHARED.get(i)).append('\t').append(t == null ? -1 : index.get(t)).append('\n');
        }
        if (d.badLuck() != null) {
            for (Map.Entry<String, List<int[]>> e : new TreeMap<>(d.badLuck().modifiers()).entrySet()) {
                StringBuilder v = new StringBuilder();
                for (int[] m : e.getValue()) {
                    v.append(v.length() == 0 ? "" : ",").append(m[0]).append(':').append(m[1]);
                }
                b.append("badluck\t").append(e.getKey()).append('\t').append(v).append('\n');
            }
        }
        b.append("end\n");
        return b.toString();
    }

    private static List<DropTable> shared(NpcDrops d) {
        return java.util.Arrays.asList(d.herb(), d.megaRare(), d.rare(), d.ultraRare(), d.rune(), d.dragon(), d.arrowsRunes(), d.kbdCustom());
    }

    private static void number(DropTable t, Map<DropTable, Integer> index, List<DropTable> order) {
        if (t == null || index.containsKey(t)) {
            return;
        }
        index.put(t, order.size());
        order.add(t);
        for (DropTable.Drop e : t.drops()) {
            if (e.kind() == DropTable.Kind.TABLE) {
                number(e.table(), index, order);
            }
        }
    }

    private static void set(StringBuilder b, String name, Set<Integer> ids) {
        StringBuilder v = new StringBuilder();
        for (int id : new TreeSet<>(ids)) {
            v.append(v.length() == 0 ? "" : ",").append(id);
        }
        b.append(name).append('\t').append(v).append('\n');
    }

    /** Every section of a resource's text, by {@link #key}. */
    static Map<String, NpcDrops> read(String text) {
        Map<String, NpcDrops> out = new LinkedHashMap<>();
        try (BufferedReader r = new BufferedReader(new java.io.StringReader(text))) {
            Section s = null;
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t", -1);
                if (f[0].equals("variant")) {
                    if (s != null) {
                        throw new IllegalStateException(RESOURCE + ": a variant inside a variant");
                    }
                    s = new Section(f[1] + "\t" + f[2]);
                    continue;
                }
                if (s == null) {
                    throw new IllegalStateException(RESOURCE + ": a line outside a variant: " + line);
                }
                if (f[0].equals("end")) {
                    out.put(s.key, s.build());
                    s = null;
                    continue;
                }
                s.line(f);
            }
            if (s != null) {
                throw new IllegalStateException(RESOURCE + ": no end for variant " + s.key);
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return out;
    }

    /** A section being read: tables are made first, their entries resolved once every table exists. */
    private static final class Section {
        final String key;
        final List<String[]> tableLines = new ArrayList<>();
        final List<List<String[]>> entryLines = new ArrayList<>();
        final Map<Integer, Integer> npcs = new TreeMap<>();
        final Map<String, Set<Integer>> sets = new LinkedHashMap<>();
        final Map<String, Integer> shared = new LinkedHashMap<>();
        final Map<String, List<int[]>> badLuck = new LinkedHashMap<>();

        Section(String key) {
            this.key = key;
        }

        void line(String[] f) {
            switch (f[0]) {
                case "table" -> {
                    if (Integer.parseInt(f[1]) != tableLines.size()) {
                        throw new IllegalStateException(RESOURCE + ": table " + f[1] + " out of order");
                    }
                    tableLines.add(f);
                    entryLines.add(new ArrayList<>());
                }
                case "nothing", "item", "sub", "accessor" -> {
                    if (entryLines.isEmpty()) {
                        throw new IllegalStateException(RESOURCE + ": an entry before any table");
                    }
                    entryLines.get(entryLines.size() - 1).add(f);
                }
                case "npc" -> npcs.put(Integer.parseInt(f[1]), Integer.parseInt(f[2]));
                case "boneless", "batBoned", "bigBoned", "dragons", "ashes" -> {
                    Set<Integer> ids = new TreeSet<>();
                    if (!f[1].isEmpty()) {
                        for (String id : f[1].split(",")) {
                            ids.add(Integer.parseInt(id));
                        }
                    }
                    sets.put(f[0], Collections.unmodifiableSet(ids));
                }
                case "shared" -> shared.put(f[1], Integer.parseInt(f[2]));
                case "badluck" -> {
                    List<int[]> entries = new ArrayList<>();
                    for (String e : f[2].split(",")) {
                        String[] kv = e.split(":");
                        entries.add(new int[] {Integer.parseInt(kv[0]), Integer.parseInt(kv[1])});
                    }
                    badLuck.put(f[1], List.copyOf(entries));
                }
                default -> throw new IllegalStateException(RESOURCE + ": unknown line " + String.join("\t", f));
            }
        }

        NpcDrops build() {
            List<DropTable> tables = new ArrayList<>();
            for (String[] f : tableLines) {
                tables.add(new DropTable(f[5], f[4], bool(f[2]), Integer.parseInt(f[3])));
            }
            for (int i = 0; i < tables.size(); i++) {
                DropTable t = tables.get(i);
                for (String[] f : entryLines.get(i)) {
                    switch (f[0]) {
                        case "nothing" -> t.add(new DropTable.Drop(DropTable.Kind.NOTHING, -1, 0, Integer.parseInt(f[1]), false, null));
                        case "item" -> t.add(new DropTable.Drop(DropTable.Kind.ITEM, Integer.parseInt(f[1]), Integer.parseInt(f[2]),
                                Integer.parseInt(f[3]), bool(f[4]), null));
                        case "sub" -> t.add(new DropTable.Drop(DropTable.Kind.TABLE, -1, 0, Integer.parseInt(f[2]), false,
                                tables.get(Integer.parseInt(f[1]))));
                        case "accessor" -> t.add(new DropTable.Accessor(Integer.parseInt(f[1]), Integer.parseInt(f[2]), Integer.parseInt(f[3])));
                        default -> throw new IllegalStateException(f[0]);
                    }
                }
            }
            tables.forEach(DropTable::seal);
            Map<Integer, DropTable> byNpc = new java.util.HashMap<>();
            npcs.forEach((npc, t) -> byNpc.put(npc, tables.get(t)));
            List<DropTable> sh = new ArrayList<>();
            for (String name : SHARED) {
                Integer t = shared.get(name);
                if (t == null) {
                    throw new IllegalStateException(RESOURCE + ": variant " + key + " has no shared " + name);
                }
                sh.add(t < 0 ? null : tables.get(t));
            }
            return new NpcDrops(Collections.unmodifiableMap(byNpc), sets.get("boneless"), sets.get("batBoned"), sets.get("bigBoned"),
                    sets.get("dragons"), sets.get("ashes"), sh.get(0), sh.get(1), sh.get(2), sh.get(3), sh.get(4), sh.get(5), sh.get(6),
                    sh.get(7), badLuck.isEmpty() ? null : new NpcDrops.BadLuck(Collections.unmodifiableMap(badLuck)));
        }

        private static boolean bool(String s) {
            if (s.equals("true")) {
                return true;
            }
            if (s.equals("false")) {
                return false;
            }
            throw new IllegalStateException(RESOURCE + ": not a boolean: " + s);
        }
    }

    /** A table built in code, for the extraction and tests: the entries and accessors as given. */
    public static DropTable table(String description, String dropTableId, boolean rare, int totalWeight, List<DropTable.Drop> drops,
            List<DropTable.Accessor> accessors) {
        DropTable t = new DropTable(description, dropTableId, rare, totalWeight);
        drops.forEach(t::add);
        accessors.forEach(t::add);
        return t;
    }

    /** Seals a table built with {@link #table} once every table it refers to exists. */
    public static void seal(DropTable t) {
        t.seal();
    }
}
