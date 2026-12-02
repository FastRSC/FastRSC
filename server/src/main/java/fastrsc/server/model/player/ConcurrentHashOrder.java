package fastrsc.server.model.player;

import java.util.ArrayList;
import java.util.List;

/**
 * The iteration order of a {@code new ConcurrentHashMap<Integer, V>()} that is only ever put into, as
 * JDK 8's (java/util/concurrent/ConcurrentHashMap.java): 16 bins to start, a new key appended to its bin,
 * the table doubled once the count reaches three quarters of it, each bin split by {@code transfer}, whose
 * nodes before the last run of one side are taken in reverse. Iteration runs the bins in index order.
 */
public final class ConcurrentHashOrder {

    /** {@code TREEIFY_THRESHOLD}: a bin this long would become a tree, or presize the table. */
    private static final int TREEIFY_THRESHOLD = 8;

    private List<List<Integer>> bins = newTable(16);
    /** {@code sizeCtl} after {@code initTable}: {@code n - (n >>> 2)}. */
    private int sizeCtl = 12;
    private int count;

    private static List<List<Integer>> newTable(int n) {
        List<List<Integer>> t = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            t.add(new ArrayList<>(2));
        }
        return t;
    }

    /** {@code ConcurrentHashMap.spread} of {@code Integer.hashCode}. */
    private static int spread(int h) {
        return (h ^ (h >>> 16)) & 0x7fffffff;
    }

    /** {@code putVal} of a key not yet in the map, then {@code addCount}'s resize. */
    public void putNew(int key) {
        List<Integer> bin = bins.get(spread(key) & (bins.size() - 1));
        bin.add(key);
        if (bin.size() >= TREEIFY_THRESHOLD) {
            throw new fastrsc.server.Unreachable("quest ids are small distinct ints and the table doubles at three quarters full, so no bin holds eight (treeifyBin)");
        }
        count++;
        while (count >= sizeCtl) {
            transfer();
        }
    }

    /** {@code transfer} into a table twice the size; {@code sizeCtl} becomes {@code (n << 1) - (n >>> 1)}. */
    private void transfer() {
        int n = bins.size();
        List<List<Integer>> next = newTable(n << 1);
        for (int i = 0; i < n; i++) {
            List<Integer> f = bins.get(i);
            if (f.isEmpty()) {
                continue;
            }
            int runBit = spread(f.get(0)) & n;
            int lastRun = 0;
            for (int p = 1; p < f.size(); p++) {
                int b = spread(f.get(p)) & n;
                if (b != runBit) {
                    runBit = b;
                    lastRun = p;
                }
            }
            List<Integer> ln = new ArrayList<>();
            List<Integer> hn = new ArrayList<>();
            List<Integer> run = f.subList(lastRun, f.size());
            if (runBit == 0) {
                ln.addAll(run);
            } else {
                hn.addAll(run);
            }
            for (int p = 0; p < lastRun; p++) {
                int key = f.get(p);
                if ((spread(key) & n) == 0) {
                    ln.add(0, key);
                } else {
                    hn.add(0, key);
                }
            }
            next.set(i, ln);
            next.set(i + n, hn);
        }
        bins = next;
        sizeCtl = (n << 1) - (n >>> 1);
    }

    /** The keys as the map's iterators give them. */
    public List<Integer> order() {
        List<Integer> out = new ArrayList<>(count);
        for (List<Integer> bin : bins) {
            out.addAll(bin);
        }
        return out;
    }

    public int size() {
        return count;
    }
}
