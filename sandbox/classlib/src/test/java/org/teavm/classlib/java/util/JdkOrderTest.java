package org.teavm.classlib.java.util;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import org.junit.jupiter.api.Test;

/** The sandbox's hash maps and sets walk in the JDK's order, through every operation that moves an entry. */
class JdkOrderTest {

    /** A key whose hash is chosen, to fill one bin past a tree's threshold. */
    record Key(int hash, int id) implements Comparable<Key> {
        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public int compareTo(Key o) {
            return Integer.compare(id, o.id);
        }
    }

    /** A key that collides and does not compare: its order in a tree comes of the tie break. */
    static final class Plain {
        final int hash;

        Plain(int hash) {
            this.hash = hash;
        }

        @Override
        public int hashCode() {
            return hash;
        }
    }

    private static List<Object> order(Map<Object, Object> m) {
        List<Object> out = new ArrayList<>();
        for (Map.Entry<Object, Object> e : m.entrySet()) {
            out.add(e.getKey());
            out.add(e.getValue());
        }
        return out;
    }

    private static Object key(Random r, List<Object> plains) {
        return switch (r.nextInt(6)) {
            case 0 -> r.nextInt(300);
            case 1 -> "k" + r.nextInt(300);
            case 2 -> (long) r.nextInt(100) << 32 | r.nextInt(100);
            case 3 -> new Key(r.nextInt(4) * 64, r.nextInt(60));
            case 4 -> plains.get(r.nextInt(plains.size()));
            default -> new Key(r.nextInt(1 << 20), r.nextInt(1000));
        };
    }

    private static void play(long seed, Map<Object, Object> jdk, Map<Object, Object> ours, boolean linked) {
        Random r = new Random(seed);
        List<Object> plains = new ArrayList<>();
        for (int i = 0; i < 40; i++) {
            plains.add(new Plain(i % 3 * 128));
        }
        for (int step = 0; step < 4000; step++) {
            Object k = key(r, plains);
            int v = r.nextInt(1000);
            int op = r.nextInt(16);
            switch (op) {
                case 0, 1, 2, 3 -> assertEquals(jdk.put(k, v), ours.put(k, v));
                case 4 -> assertEquals(jdk.remove(k), ours.remove(k));
                case 5 -> assertEquals(jdk.computeIfAbsent(k, x -> v), ours.computeIfAbsent(k, x -> v));
                case 6 -> assertEquals(jdk.compute(k, (x, o) -> v % 7 == 0 ? null : v), ours.compute(k, (x, o) -> v % 7 == 0 ? null : v));
                case 7 -> assertEquals(jdk.merge(k, v, (a, b) -> v % 5 == 0 ? null : v), ours.merge(k, v, (a, b) -> v % 5 == 0 ? null : v));
                case 8 -> assertEquals(jdk.putIfAbsent(k, v), ours.putIfAbsent(k, v));
                case 9 -> assertEquals(jdk.computeIfPresent(k, (x, o) -> v % 3 == 0 ? null : v),
                        ours.computeIfPresent(k, (x, o) -> v % 3 == 0 ? null : v));
                case 10 -> {
                    Iterator<Object> a = jdk.keySet().iterator();
                    Iterator<Object> b = ours.keySet().iterator();
                    int drop = r.nextInt(5);
                    for (int i = 0; a.hasNext() && b.hasNext(); i++) {
                        assertEquals(a.next(), b.next());
                        if (i % 7 == drop) {
                            a.remove();
                            b.remove();
                        }
                    }
                }
                case 11 -> assertEquals(jdk.keySet().remove(k), ours.keySet().remove(k));
                case 12 -> assertEquals(jdk.get(k), ours.get(k));
                case 13 -> {
                    Map<Object, Object> more = new HashMap<>();
                    for (int i = r.nextInt(40); i > 0; i--) {
                        more.put(key(r, plains), i);
                    }
                    jdk.putAll(more);
                    ours.putAll(more);
                }
                case 14 -> {
                    if (r.nextInt(40) == 0) {
                        jdk.clear();
                        ours.clear();
                    }
                }
                default -> assertEquals(jdk.entrySet().remove(Map.entry(k, v)), ours.entrySet().remove(Map.entry(k, v)));
            }
            assertEquals(order(jdk), order(ours), "seed " + seed + " step " + step + " op " + op);
        }
        if (!linked) {
            assertEquals(order(new HashMap<>(jdk)), order(new THashMap<>(ours)), "a copy");
            @SuppressWarnings("unchecked")
            Map<Object, Object> jdkClone = (Map<Object, Object>) ((HashMap<Object, Object>) jdk).clone();
            @SuppressWarnings("unchecked")
            Map<Object, Object> clone = (Map<Object, Object>) ((THashMap<Object, Object>) ours).clone();
            assertEquals(order(jdkClone), order(clone), "a clone");
        }
    }

    @Test
    void aHashMapWalksAsTheJdks() {
        for (long seed = 0; seed < 40; seed++) {
            play(seed, new HashMap<>(), new THashMap<>(), false);
            play(seed, new HashMap<>(seed == 1 ? 0 : (int) seed * 3), new THashMap<>(seed == 1 ? 0 : (int) seed * 3), false);
            play(seed, HashMap.newHashMap((int) seed), THashMap.newHashMap((int) seed), false);
        }
    }

    @Test
    void aLinkedHashMapWalksAsTheJdks() {
        for (long seed = 0; seed < 20; seed++) {
            play(seed, new LinkedHashMap<>(), new TLinkedHashMap<>(), true);
            play(seed, new LinkedHashMap<>(16, 0.75f, true) {
                @Override
                protected boolean removeEldestEntry(Map.Entry<Object, Object> eldest) {
                    return size() > 50;
                }
            }, new TLinkedHashMap<>(16, 0.75f, true) {
                @Override
                protected boolean removeEldestEntry(Map.Entry<Object, Object> eldest) {
                    return size() > 50;
                }
            }, true);
        }
    }

    @Test
    void aHashSetWalksAsTheJdks() {
        Random r = new Random(7);
        for (int round = 0; round < 200; round++) {
            List<Object> items = new ArrayList<>();
            for (int i = r.nextInt(200); i > 0; i--) {
                items.add(r.nextBoolean() ? (Object) r.nextInt(5000) : "s" + r.nextInt(5000));
            }
            Set<Object> jdk = new HashSet<>(items);
            Set<Object> ours = new THashSet<>(items);
            assertEquals(new ArrayList<>(jdk), new ArrayList<>(ours));
            Set<Object> jdkSized = HashSet.newHashSet(round);
            Set<Object> oursSized = THashSet.newHashSet(round);
            jdkSized.addAll(items);
            oursSized.addAll(items);
            for (int i = 0; i < items.size(); i += 3) {
                jdkSized.remove(items.get(i));
                oursSized.remove(items.get(i));
            }
            assertEquals(new ArrayList<>(jdkSized), new ArrayList<>(oursSized));
            assertEquals(new ArrayList<>(new LinkedHashSet<>(items)), new ArrayList<>(new TLinkedHashSet<>(items)));
        }
    }
}
