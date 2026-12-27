package fastrsc.server.persist;

import fastrsc.server.social.Notice;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A name's friends, ignores and four stored privacy settings as the bus orders the changes to them: what a save stores and
 * a login reads, each change made to them as its own session's packet makes it to the player's ({@code Friends}), without
 * its limits or lines. A deliberate deviation (design §2, D-socials-every-realm).
 */
public final class Socials {

    /** The cache key a row keeps the waiting delayed ignores under: {@code hash:expiry:adds} entries, the expiry wall time in ms. */
    public static final String DELAYED_IGNORES_KEPT = "delayed_ignores";

    /** By hash, the stored order: the name as added and its former name. */
    public final TreeMap<Long, String[]> friends = new TreeMap<>();
    /** In the order added, a name twice when ignored twice. */
    public final List<Long> ignores = new ArrayList<>();
    /** Each ignored hash's former name's hash, kept when the hash is unignored. */
    public final TreeMap<Long, Long> ignoreFormerHashes = new TreeMap<>();
    /** Chat, private, trade, duel. */
    public final int[] privacy = new int[4];
    /** The waiting delayed ignores by hash: when each comes off, wall time in ms, and how many listings it takes off. */
    public final TreeMap<Long, long[]> delayed = new TreeMap<>();

    /** The row's. */
    public static Socials of(CharacterRow row) {
        Socials s = new Socials();
        for (CharacterRow.Friend f : row.friends()) {
            s.friends.put(f.hash(), new String[] {f.name(), f.formerName() == null ? "" : f.formerName()});
        }
        for (CharacterRow.Ignore g : row.ignores()) {
            s.ignores.add(g.hash());
            s.ignoreFormerHashes.put(g.hash(), g.formerHash());
        }
        CharacterRow.Settings t = row.settings();
        s.privacy[0] = t.blockChat();
        s.privacy[1] = t.blockPrivate();
        s.privacy[2] = t.blockTrade();
        s.privacy[3] = t.blockDuel();
        if (row.cache().get(DELAYED_IGNORES_KEPT) instanceof String kept) {
            s.delayed.putAll(delayedOf(kept));
        }
        return s;
    }

    /** A copy, changed apart from this. */
    public Socials copy() {
        Socials s = new Socials();
        friends.forEach((h, v) -> s.friends.put(h, v.clone()));
        s.ignores.addAll(ignores);
        s.ignoreFormerHashes.putAll(ignoreFormerHashes);
        System.arraycopy(privacy, 0, s.privacy, 0, 4);
        delayed.forEach((h, v) -> s.delayed.put(h, v.clone()));
        return s;
    }

    /** {@code row} with these in place of its own, as its save stores them and a login reads them. */
    public CharacterRow put(CharacterRow row, SocialsAt at) {
        List<CharacterRow.Friend> f = new ArrayList<>(friends.size());
        friends.forEach((hash, v) -> f.add(new CharacterRow.Friend(hash, v[0], v[1])));
        List<CharacterRow.Ignore> g = new ArrayList<>(ignores.size());
        for (long hash : ignores) {
            g.add(new CharacterRow.Ignore(hash, ignoreFormerHashes.getOrDefault(hash, 0L)));
        }
        CharacterRow.Settings t = row.settings();
        CharacterRow.Settings settings = new CharacterRow.Settings(privacy[0], privacy[1], privacy[2], privacy[3], t.cameraAuto(),
                t.oneMouse(), t.soundOff());
        Map<String, Object> cache = new TreeMap<>(row.cache());
        String kept = keptDelayed();
        if (kept != null) {
            cache.put(DELAYED_IGNORES_KEPT, kept);
        } else {
            cache.remove(DELAYED_IGNORES_KEPT);
        }
        return row.withSocials(f, g, settings, cache, at);
    }

    /** The waiting delayed ignores as a row's cache keeps them; null for none. */
    public String keptDelayed() {
        if (delayed.isEmpty()) {
            return null;
        }
        StringBuilder b = new StringBuilder();
        delayed.forEach((hash, d) -> b.append(b.isEmpty() ? "" : ";").append(hash).append(':').append(d[0]).append(':').append(d[1]));
        return b.toString();
    }

    /** {@code change} made, each delayed ignore due by {@code now} first taken off. */
    public void apply(Notice.SocialChange change, long now) {
        expire(now);
        switch (change) {
            case Notice.SocialChange.FriendAdded a -> friends.put(a.hash(), new String[] {a.name(), a.formerName()});
            case Notice.SocialChange.FriendRemoved r -> friends.remove(r.hash());
            case Notice.SocialChange.IgnoreAdded a -> {
                ignores.add(a.hash());
                ignoreFormerHashes.put(a.hash(), a.formerHash());
            }
            case Notice.SocialChange.DelayedIgnoreAdded a -> {
                ignores.add(a.hash());
                ignoreFormerHashes.put(a.hash(), 0L);
                long[] d = delayed.get(a.hash());
                delayed.put(a.hash(), new long[] {a.expires(), d == null ? 1 : d[1] + 1});
            }
            case Notice.SocialChange.IgnoreRemoved r -> {
                ignores.remove(Long.valueOf(r.hash()));
                if (!ignores.contains(r.hash())) {
                    delayed.remove(r.hash());
                }
            }
            case Notice.SocialChange.PrivacyChanged c -> {
                if (c.setting() >= 0 && c.setting() < privacy.length) {
                    privacy[c.setting()] = c.value();
                }
            }
        }
    }

    /** Each delayed ignore due by {@code now} taken off, one listing for each add it stands for. */
    public void expire(long now) {
        if (delayed.isEmpty()) {
            return;
        }
        var due = delayed.entrySet().iterator();
        while (due.hasNext()) {
            var e = due.next();
            if (e.getValue()[0] <= now) {
                for (long i = 0; i < e.getValue()[1]; i++) {
                    ignores.remove(e.getKey());
                }
                due.remove();
            }
        }
    }

    /**
     * A rename as every lister's world makes it ({@code Friends.renamed}): a friend of the old name moved to the new one, a
     * released name's former name kept with "$"; one listing of the old name's ignores moved to the list's end under the
     * new name, the old kept as its former. Whether they named it.
     */
    public boolean renamed(String formerName, String newName, long oldHash, long newHash, boolean released) {
        boolean named = false;
        if (friends.remove(oldHash) != null) {
            friends.put(newHash, new String[] {newName, released ? "$" + formerName : formerName});
            named = true;
        }
        if (ignores.remove(Long.valueOf(oldHash))) {
            ignores.add(newHash);
            ignoreFormerHashes.put(newHash, oldHash);
            named = true;
        }
        return named;
    }

    /** A row cache's kept delayed ignores; an entry set by hand that is not one is passed over. */
    private static Map<Long, long[]> delayedOf(String kept) {
        Map<Long, long[]> out = new TreeMap<>();
        for (String entry : kept.split(";")) {
            String[] f = entry.split(":");
            try {
                out.put(Long.parseLong(f[0]), new long[] {Long.parseLong(f[1]), Integer.parseInt(f[2])});
            } catch (NumberFormatException | ArrayIndexOutOfBoundsException e) {
                // A value set by hand (::setcache) that is not one of these: nothing waits for it.
            }
        }
        return out;
    }
}
