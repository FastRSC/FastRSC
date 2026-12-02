package fastrsc.server.social;

import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.LongFunction;

/**
 * The backbone of one world in one JVM, upstream's own scope: the accounts its store holds, its own players as the only
 * ones online, and every notice applied to them at once. Game thread only.
 */
public final class LocalBackbone implements Backbone {

    /** The players table as an index, by lower-cased username: what {@code LOWER(username) = LOWER(?)} matches. */
    private final Map<String, Account> accounts = new HashMap<>();
    private final LongFunction<Peer> online;
    private Notice.Receiver world;
    private int privateMessagesSent;

    /**
     * @param stored every account the store holds at boot
     * @param online the world's own player with a hash, null for none ({@code World.getPlayer(long)})
     */
    public LocalBackbone(List<Account> stored, LongFunction<Peer> online) {
        this.online = online;
        for (Account a : stored) {
            put(a);
        }
    }

    /** The world's socials, which apply every notice. */
    public void receiver(Notice.Receiver r) {
        this.world = r;
    }

    /** An account made, or saved with its group: the index follows the players table. */
    @Override
    public void put(Account a) {
        accounts.put(a.username().toLowerCase(Locale.ROOT), a);
    }

    @Override
    public void renamed(String formerName, Account now) {
        accounts.remove(formerName.toLowerCase(Locale.ROOT));
        put(now);
    }

    @Override
    public Account account(String username) {
        return accounts.get(username.toLowerCase(Locale.ROOT));
    }

    @Override
    public Peer online(long usernameHash) {
        return online.apply(usernameHash);
    }

    @Override
    public int nextPrivateMessage() {
        return ++privateMessagesSent;
    }

    @Override
    public void publish(Notice n) {
        world.everyone(n);
    }

    @Override
    public void send(long to, Notice n) {
        world.one(to, n);
    }
}
