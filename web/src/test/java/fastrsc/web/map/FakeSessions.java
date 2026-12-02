package fastrsc.web.map;

import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import java.io.IOException;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.LongSupplier;
import org.jspecify.annotations.Nullable;

/**
 * The admin API's map sessions as a test holds them, outliving every {@link StaffAuth} and service over it: accounts by
 * name and password, and sessions by token, each lasting {@link #IDLE} after its last resolve and {@link #MAX} after its
 * login, as the API's do. {@link #revoke} ends an account's sessions as the API does at a ban, a password change or a
 * change of group. Thread-safe.
 */
final class FakeSessions implements StaffLogins {

    static final long IDLE = Duration.ofDays(30).toMillis();
    static final long MAX = Duration.ofDays(90).toMillis();

    private record Account(
            String name, String password, int group, String groupName, boolean staff, List<String> characters) {}

    private static final class Row {
        final String id;
        final String username;
        final long createdMs;
        long expiresMs;

        Row(String id, String username, long createdMs) {
            this.id = id;
            this.username = username;
            this.createdMs = createdMs;
            this.expiresMs = createdMs + IDLE;
        }
    }

    private final LongSupplier clock;
    private final SecureRandom random = new SecureRandom();
    private final Map<String, Account> accounts = new HashMap<>();
    private final Map<String, Row> byToken = new HashMap<>();
    final List<String> ends = new ArrayList<>();
    final List<String> userAgents = new ArrayList<>();
    volatile boolean down;
    volatile boolean endsDown;
    volatile Duration held = Duration.ofMinutes(2);
    int logins;
    int resolves;

    FakeSessions(LongSupplier clock) {
        this.clock = clock;
    }

    FakeSessions() {
        this(System::currentTimeMillis);
    }

    /** A staff member of {@code group}, owning the character of its own name. */
    synchronized FakeSessions staff(String name, String password, int group, String groupName) {
        accounts.put(name.toLowerCase(Locale.ROOT), new Account(name, password, group, groupName, true, List.of(name)));
        return this;
    }

    /** A player, owning {@code characters}. */
    synchronized FakeSessions player(String name, String password, List<String> characters) {
        accounts.put(name.toLowerCase(Locale.ROOT), new Account(name, password, 10, "Player", false, characters));
        return this;
    }

    /** Ends every session of {@code name}'s, as the API does once the account is banned, demoted or its password changed. */
    synchronized void revoke(String name) {
        byToken.values().removeIf(r -> r.username.equalsIgnoreCase(name));
    }

    /** Sends {@code name}'s sessions another scope without ending them: a player's, owning its own character. */
    synchronized void demote(String name) {
        Account a = accounts.get(name.toLowerCase(Locale.ROOT));
        accounts.put(
                name.toLowerCase(Locale.ROOT), new Account(a.name, a.password, 10, "Player", false, List.of(a.name)));
    }

    synchronized int live() {
        return byToken.size();
    }

    @Override
    public synchronized @Nullable Started login(String name, String password, String peer, String userAgent)
            throws IOException {
        if (down) {
            throw new IOException("down");
        }
        logins++;
        Account a = accounts.get(name.toLowerCase(Locale.ROOT));
        if (a == null || !a.password.equals(password)) {
            return null;
        }
        userAgents.add(userAgent);
        byte[] b = new byte[32];
        random.nextBytes(b);
        String token = Base64.getUrlEncoder().withoutPadding().encodeToString(b);
        Row r = new Row("s" + logins, name, clock.getAsLong());
        byToken.put(token, r);
        return new Started(token, live(r));
    }

    @Override
    public synchronized @Nullable Live resolve(String token) throws IOException {
        if (down) {
            throw new IOException("down");
        }
        resolves++;
        Row r = byToken.get(token);
        if (r == null) {
            return null;
        }
        long now = clock.getAsLong();
        if (now >= r.expiresMs || now >= r.createdMs + MAX) {
            byToken.remove(token);
            ends.add(r.id + " expired");
            return null;
        }
        r.expiresMs = Math.min(now + IDLE, r.createdMs + MAX);
        return live(r);
    }

    @Override
    public synchronized void logout(String token) throws IOException {
        if (endsDown) {
            throw new IOException("down");
        }
        Row r = byToken.remove(token);
        if (r != null) {
            ends.add(r.id + " logout");
        }
    }

    @Override
    public Duration heldWhileUnreachable() {
        return held;
    }

    /** What a staff member of {@code group} reads under upstream's split ({@link StaffRules#DEFAULT}). */
    static Reads reads(int group) {
        java.util.Set<Capability> held = StaffRules.DEFAULT.held(group);
        return new Reads(
                held.contains(Capability.LOGS_CHAT), held.contains(Capability.SEE_PRIVATE), held.contains(Capability.CHARACTER));
    }

    /** Moves {@code name} to {@code group}, a staff group, without ending its sessions, as the API does. */
    synchronized void regroup(String name, int group, String groupName) {
        Account a = accounts.get(name.toLowerCase(Locale.ROOT));
        accounts.put(name.toLowerCase(Locale.ROOT), new Account(a.name, a.password, group, groupName, true, a.characters));
    }

    private Live live(Row r) {
        Account a = accounts.get(r.username.toLowerCase(Locale.ROOT));
        return new Live(new Login(r.id, a.name, a.group, a.groupName, a.staff, a.characters, reads(a.group)), r.expiresMs);
    }
}
