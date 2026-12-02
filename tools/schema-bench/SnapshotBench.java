package fastrsc.backbone.store;

import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterRow.Slot;
import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The game thread's side of a save: what building the save's snapshot of a player allocates, as {@code Logins.toRow}
 * builds it today (a {@link Slot} a slot of each container, the cache, quests and kills copied into maps), against the
 * same snapshot as arrays, and as arrays of only the containers changed since the last save.
 */
public final class SnapshotBench {

    record Item(int id, int amount, boolean noted, boolean wielded) {}

    public static void main(String[] a) {
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        int n = 20_000;
        List<List<Item>> inv = new ArrayList<>();
        List<List<Item>> bank = new ArrayList<>();
        List<Map<String, Object>> cache = new ArrayList<>();
        List<Map<Integer, Integer>> quests = new ArrayList<>();
        List<Map<Integer, Integer>> kills = new ArrayList<>();
        for (long id = 1; id <= n; id++) {
            CharacterRow r = SchemaBench.gen(id, false);
            inv.add(r.inventory().stream().map(s -> new Item(s.id(), s.amount(), s.noted(), s.wielded())).toList());
            bank.add(r.bank().stream().map(s -> new Item(s.id(), s.amount(), s.noted(), s.wielded())).toList());
            cache.add(new java.util.HashMap<>(r.cache()));
            quests.add(new LinkedHashMap<>(r.quests()));
            kills.add(new TreeMap<>(r.kills()));
        }
        long sink = 0;
        for (int round = 0; round < 4; round++) {
            long a0 = threads.getCurrentThreadAllocatedBytes();
            long c0 = threads.getCurrentThreadCpuTime();
            for (int i = 0; i < n; i++) {
                List<Slot> in = new ArrayList<>();
                for (int k = 0; k < inv.get(i).size(); k++) {
                    Item it = inv.get(i).get(k);
                    in.add(new Slot(k, it.id(), it.amount(), it.noted(), it.wielded()));
                }
                List<Slot> b = new ArrayList<>();
                for (int k = 0; k < bank.get(i).size(); k++) {
                    Item it = bank.get(i).get(k);
                    b.add(new Slot(k, it.id(), it.amount(), it.noted(), false));
                }
                Map<String, Object> c = new TreeMap<>(cache.get(i));
                Map<Integer, Integer> q = new LinkedHashMap<>(quests.get(i));
                Map<Integer, Integer> kl = new TreeMap<>(kills.get(i));
                sink += in.size() + b.size() + c.size() + q.size() + kl.size();
            }
            long slots = threads.getCurrentThreadAllocatedBytes() - a0;
            long slotsCpu = threads.getCurrentThreadCpuTime() - c0;
            a0 = threads.getCurrentThreadAllocatedBytes();
            c0 = threads.getCurrentThreadCpuTime();
            for (int i = 0; i < n; i++) {
                sink += arrays(inv.get(i)).length + arrays(bank.get(i)).length;
                Map<String, Object> m = cache.get(i);
                short[] keys = new short[m.size()];
                String[] values = new String[m.size()];
                int k = 0;
                for (Map.Entry<String, Object> e : m.entrySet()) {
                    keys[k] = (short) e.getKey().length();
                    values[k++] = e.getValue() instanceof String s ? s : null;
                }
                int[] qa = new int[quests.get(i).size() * 2];
                int[] ka = new int[kills.get(i).size() * 2];
                sink += keys.length + values.length + qa.length + ka.length;
            }
            long arrays = threads.getCurrentThreadAllocatedBytes() - a0;
            long arraysCpu = threads.getCurrentThreadCpuTime() - c0;
            a0 = threads.getCurrentThreadAllocatedBytes();
            c0 = threads.getCurrentThreadCpuTime();
            for (int i = 0; i < n; i++) {
                // a save whose bank has not changed since the last copies the inventory alone
                sink += arrays(inv.get(i)).length;
            }
            long dirty = threads.getCurrentThreadAllocatedBytes() - a0;
            long dirtyCpu = threads.getCurrentThreadCpuTime() - c0;
            if (round == 3) {
                System.out.printf("snapshot a save: Slot lists and copied maps %.0f bytes %.2f us; arrays %.0f bytes %.2f us;"
                        + " the changed containers' arrays alone (the inventory) %.0f bytes %.2f us%n", (double) slots / n,
                        slotsCpu / 1e3 / n, (double) arrays / n, arraysCpu / 1e3 / n, (double) dirty / n, dirtyCpu / 1e3 / n);
            }
        }
        System.out.println(sink > 0 ? "" : "?");
    }

    static int[] arrays(List<Item> items) {
        int[] out = new int[items.size() * 2];
        boolean[] flags = new boolean[items.size()];
        for (int k = 0; k < items.size(); k++) {
            Item it = items.get(k);
            out[2 * k] = it.id();
            out[2 * k + 1] = it.amount();
            flags[k] = it.noted();
        }
        return out;
    }
}
