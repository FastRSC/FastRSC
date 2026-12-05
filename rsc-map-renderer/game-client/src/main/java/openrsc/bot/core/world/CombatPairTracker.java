package openrsc.bot.core.world;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import openrsc.bot.api.Attackable;
import openrsc.bot.api.Npc;
import openrsc.bot.api.Player;

public final class CombatPairTracker {

    private static final Object SELF = new Object();

    /** A mob in combat this tick: where it stands, and which of the two combat sprites it shows. */
    private record MobState(int sprite, int x, int z) {}

    private static boolean inCombat(int sprite) {
        return sprite == 8 || sprite == 9;
    }

    // Only mobs in combat are kept: a mob out of combat, or out of view, breaks a pair and counts as newly in
    // combat alike, so neither needs a state of its own.
    private IdentityHashMap<Object, MobState> prev = new IdentityHashMap<>();
    private IdentityHashMap<Object, MobState> spare = new IdentityHashMap<>();

    private final IdentityHashMap<Object, Object> pairs = new IdentityHashMap<>();

    private Map<Object, Object> pairsSnapshot = Map.of();
    private boolean pairsChanged;

    public void onTickBoundary(
            List<? extends Npc> npcs, List<? extends Player> players, int selfX, int selfZ, int selfSprite) {
        IdentityHashMap<Object, MobState> cur = spare;
        cur.clear();
        for (Npc n : npcs) {
            note(cur, n, n.sprite(), n.x(), n.z());
        }
        for (Player p : players) {
            note(cur, p, p.sprite(), p.x(), p.z());
        }
        note(cur, SELF, selfSprite, selfX, selfZ);

        dropInvalidPairs(cur);
        pairUnpaired(cur);

        spare = prev;
        prev = cur;
        if (pairsChanged) {
            pairsSnapshot = Map.copyOf(pairs);
            pairsChanged = false;
        }
    }

    private static void note(IdentityHashMap<Object, MobState> cur, Object mob, int sprite, int x, int z) {
        if (inCombat(sprite)) {
            cur.put(mob, new MobState(sprite, x, z));
        } else {
            cur.remove(mob);
        }
    }

    private void dropInvalidPairs(Map<Object, MobState> cur) {
        if (pairs.isEmpty()) {
            return;
        }
        List<Object> dead = new ArrayList<>();
        pairs.forEach((k, v) -> {
            MobState a = cur.get(k);
            MobState b = cur.get(v);
            if (a == null || b == null || a.x() != b.x() || a.z() != b.z()) {
                dead.add(k);
            }
        });
        for (Object k : dead) {
            Object other = pairs.remove(k);
            if (other != null) {
                pairs.remove(other);
            }
            pairsChanged = true;
        }
    }

    private void pairUnpaired(Map<Object, MobState> cur) {
        if (cur.isEmpty()) {
            return;
        }
        Map<Long, List<Object>> byTile = new HashMap<>();
        cur.forEach((m, s) -> {
            if (!pairs.containsKey(m)) {
                byTile.computeIfAbsent(((long) s.x() << 32) | (s.z() & 0xffffffffL), k -> new ArrayList<>())
                        .add(m);
            }
        });

        for (List<Object> group : byTile.values()) {
            List<Object> eights = new ArrayList<>();
            List<Object> nines = new ArrayList<>();
            for (Object m : group) {
                (cur.get(m).sprite() == 8 ? eights : nines).add(m);
            }
            if (eights.size() == 1 && nines.size() == 1) {
                pair(eights.get(0), nines.get(0));
                continue;
            }
            Object newEight = soleNewlyInCombat(eights);
            Object newNine = soleNewlyInCombat(nines);
            if (newEight != null && newNine != null) {
                pair(newEight, newNine);
            }
        }
    }

    private Object soleNewlyInCombat(List<Object> mobs) {
        Object sole = null;
        for (Object m : mobs) {
            if (!prev.containsKey(m)) {
                if (sole != null) {
                    return null;
                }
                sole = m;
            }
        }
        return sole;
    }

    private void pair(Object a, Object b) {
        pairs.put(a, b);
        pairs.put(b, a);
        pairsChanged = true;
    }

    public Attackable opponentOfSelf() {
        return asAttackable(pairsSnapshot.get(SELF));
    }

    public Attackable opponentOf(Attackable mob) {
        return asAttackable(pairsSnapshot.get(mob));
    }

    private static Attackable asAttackable(Object mob) {
        return mob instanceof Attackable a ? a : null;
    }
}
