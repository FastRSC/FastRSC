package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.backbone.store.StaffAuctionRows;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffRules;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.SecureRandom;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.function.Consumer;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/**
 * A realm's auction house on the website (docs/staff-pages.md, Auction house): its listings for anyone to read, each named
 * by a handle, and a staff member's delete of one, handed to a running world of the realm, which makes it as its in-game
 * "[Staff] Delete Item" makes one ({@code Market.staffDelete}). The website adds only the request's row, its capability
 * check, the handle's and the transport: the world's removal marks the row made in its own transaction, so a request is
 * made once whatever the deliveries, and a request no live world of the realm can make is refused.
 *
 * <p>A handle is an HMAC of the realm, the listing and its version, under a key this website drew at its start: it names
 * no id, and one read before the listing changed, or before the website restarted, finds no listing.
 */
public final class StaffAuctions {

    /** How long a posted request goes unanswered before it is posted again (the post may be lost, or its world gone). */
    static final long REPOST_MS = 15_000;

    /** A listing as players see it in the game's auction house, and its handle. */
    public record Listing(String handle, int item, int amount, int price, String seller) {}

    /** A request and where it stands: pending until made or refused, its line, and the world it was posted to. */
    public record Outcome(String requestId, String status, String line, Integer world, String realm, String issuer, long atMs) {

        public boolean done() {
            return !status.equals("pending");
        }
    }

    private final Accounts accounts;
    private final Database db;
    private final SecretKeySpec key;

    StaffAuctions(Accounts accounts) {
        this.accounts = accounts;
        this.db = accounts.deployment().db();
        byte[] k = new byte[32];
        new SecureRandom().nextBytes(k);
        this.key = new SecretKeySpec(k, "HmacSHA256");
    }

    Database database() {
        return db;
    }

    /** Whether {@code realm}'s conf has the auction house. */
    public boolean has(String realm) {
        return accounts.rules(realm).auctionHouse();
    }

    /** The realm's listings not sold out, in id order; none for a realm without the auction house. */
    public List<Listing> listings(String realm) {
        if (!has(realm)) {
            return List.of();
        }
        return db.snapshot(c -> {
            List<Listing> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.version, a.item_id, a.amount_left, a.price, a.seller_name"
                    + " FROM auctions a JOIN realms r ON r.id = a.realm WHERE r.name = ? AND NOT a.sold_out AND a.amount_left > 0 ORDER BY a.id")) {
                p.setString(1, realm);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new Listing(handle(realm, rs.getInt(1), rs.getInt(2)), rs.getInt(3), rs.getInt(4), rs.getInt(5), rs.getString(6)));
                    }
                }
            }
            return out;
        });
    }

    String handle(String realm, int id, int version) {
        try {
            Mac m = Mac.getInstance("HmacSHA256");
            m.init(key);
            byte[] mac = m.doFinal((realm + ":" + id + ":" + version).getBytes(StandardCharsets.UTF_8));
            return Base64.getUrlEncoder().withoutPadding().encodeToString(java.util.Arrays.copyOf(mac, 16));
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * The listing {@code handle} of {@code realm} deleted by {@code staff}, its id {@code requestId} the page's: posted to a
     * live world of the realm, answered made or refused there; asked again with the same id, the outcome it had. Refused
     * here, nothing stored, below the {@code auction} capability, for a handle that names no listing as it stands, and
     * while no live world of the realm takes the request.
     */
    public Outcome delete(StaffActor staff, String requestId, String realm, String handle) {
        String id = StaffEdits.uuid(requestId);
        if (!has(realm)) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "realm " + realm + " has no auction house");
        }
        List<Message> after = new ArrayList<>();
        Outcome o = db.tx(c -> {
            after.clear();
            Outcome known = read(c, id);
            if (known != null) {
                return mine(c, staff, id, known);
            }
            int rank = allowed(c, staff.userId(), staff.group(), staff.name());
            short realmId = PgCharacterStore.realmId(c, realm);
            int[] listing = null;
            try (PreparedStatement p = c.prepareStatement("SELECT id, version FROM auctions WHERE realm = ? AND NOT sold_out AND amount_left > 0")) {
                p.setShort(1, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next() && listing == null) {
                        if (handle(realm, rs.getInt(1), rs.getInt(2)).equals(handle)) {
                            listing = new int[] {rs.getInt(1), rs.getInt(2)};
                        }
                    }
                }
            }
            if (listing == null) {
                throw new Accounts.Refused(Accounts.Refusal.TAKEN, "the listing has changed or is gone");
            }
            Live world = liveWorld(c, realmId);
            if (world == null) {
                throw new Accounts.Refused(Accounts.Refusal.ONLINE, "world offline");
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO staff_auction_ops (request_id, realm, auction_id, version, op, issuer_user,"
                    + " issuer_name, issuer_group, status, world, instance) VALUES (?::uuid, ?, ?, ?, 'delete', ?, ?, ?, 'pending', ?, ?)"
                    + " ON CONFLICT (request_id) DO NOTHING")) {
                p.setString(1, id);
                p.setShort(2, realmId);
                p.setInt(3, listing[0]);
                p.setInt(4, listing[1]);
                p.setLong(5, staff.userId());
                p.setString(6, staff.name());
                p.setInt(7, rank);
                p.setInt(8, world.number());
                p.setLong(9, world.instance());
                if (p.executeUpdate() == 0) {
                    return mine(c, staff, id, read(c, id));
                }
            }
            post(c, id, world.number(), staff.name(), rank, listing[0], listing[1], after);
            return read(c, id);
        });
        accounts.flush(after);
        return o;
    }

    /**
     * The issuer's group, the stricter of their stored rank (a player's while banned), locked {@code FOR SHARE}, and
     * {@code sessionGroup}: refused below the {@code auction} capability, or once their user is gone.
     */
    private int allowed(Connection c, long user, int sessionGroup, String name) throws SQLException {
        Integer stored;
        try (PreparedStatement p = c.prepareStatement("SELECT rank, banned_until_ms FROM users WHERE id = ? FOR SHARE")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                stored = !rs.next() ? null : accounts.bannedNow(rs.getLong(2)) ? StaffRules.USER : rs.getInt(1);
            }
        }
        if (stored == null) {
            throw new Accounts.Refused(Accounts.Refusal.DENIED, "no such staff member");
        }
        int rank = Math.max(stored, sessionGroup);
        if (!StaffRuleRows.read(c).allows(rank, StaffRules.Capability.AUCTION)) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, name + " may not manage the auction house");
        }
        return rank;
    }

    /** A live world: its number and instance. */
    private record Live(int number, long instance) {}

    /** The live world of the realm that takes the website's auction house requests, the lowest numbered; null for none. */
    private Live liveWorld(Connection c, short realmId) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT number, instance FROM worlds WHERE realm = ? AND up"
                + " AND heartbeat > now() - make_interval(secs => ?) AND staff_auction IS NOT DISTINCT FROM instance ORDER BY number LIMIT 1")) {
            p.setShort(1, realmId);
            p.setDouble(2, accounts.deployment().expiry().toMillis() / 1000.0);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                return new Live(rs.getInt(1), rs.getLong(2));
            }
        }
    }

    private void post(Connection c, String id, int world, String issuer, int group, int auction, int version, List<Message> after) {
        StaffOrder.AuctionDelete order = new StaffOrder.AuctionDelete(id, world, issuer, group, auction, version);
        accounts.within(c, after, Message.of(world, Wire.STAFF, Wire.staff(new Wire.Staff("", order))));
    }

    /** {@code known}, a request asked for again: the asker's alone. */
    private static Outcome mine(Connection c, StaffActor staff, String id, Outcome known) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT issuer_user FROM staff_auction_ops WHERE request_id = ?::uuid")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next() && rs.getLong(1) != staff.userId()) {
                    throw new Accounts.Refused(Accounts.Refusal.RULES, "that request id is another staff member's");
                }
            }
        }
        return known;
    }

    /** The request {@code requestId} as it stands, the asker's alone; null for none. */
    public Outcome outcome(StaffActor staff, String requestId) {
        String id = StaffEdits.uuid(requestId);
        return db.snapshot(c -> {
            Outcome o = read(c, id);
            return o == null ? null : mine(c, staff, id, o);
        });
    }

    private static Outcome read(Connection c, String id) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT o.request_id, o.status, o.result, o.world, r.name, o.issuer_name,"
                + " (extract(epoch FROM o.created_at) * 1000)::bigint FROM staff_auction_ops o JOIN realms r ON r.id = o.realm"
                + " WHERE o.request_id = ?::uuid")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                return new Outcome(rs.getString(1), rs.getString(2), rs.getString(3), (Integer) rs.getObject(4), rs.getString(5),
                        rs.getString(6), rs.getLong(7));
            }
        }
    }

    /**
     * The pending requests unanswered past {@link #REPOST_MS}, each looked at again in a transaction of its own under its
     * row's lock: refused when its issuer no longer holds the capability, or no live world of its realm takes it ("world
     * offline"); else posted again, to its world while that is still the live one, else to the realm's live one. Posting a
     * request twice, or to two worlds, makes it once: the removal's transaction marks it made only while it is pending.
     *
     * @return how many were looked at
     */
    public int sweep(Consumer<String> log) {
        List<String> due = db.snapshot(c -> {
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT request_id FROM staff_auction_ops WHERE status = 'pending'"
                    + " AND updated_at < now() - make_interval(secs => ?) ORDER BY updated_at LIMIT 200")) {
                p.setDouble(1, REPOST_MS / 1000.0);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
            }
            return out;
        });
        for (String id : due) {
            try {
                settle(id);
            } catch (RuntimeException e) {
                log.accept("staff auction: request " + id + " to be tried again: " + e);
            }
        }
        return due.size();
    }

    /** The pending request {@code id} looked at again ({@link #sweep}). */
    void settle(String id) {
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            Long user;
            String issuer;
            int group;
            short realmId;
            int auction;
            int version;
            try (PreparedStatement p = c.prepareStatement("SELECT issuer_user, issuer_name, issuer_group, realm, auction_id, version"
                    + " FROM staff_auction_ops WHERE request_id = ?::uuid AND status = 'pending' FOR UPDATE")) {
                p.setString(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    user = (Long) rs.getObject(1);
                    issuer = rs.getString(2);
                    group = rs.getInt(3);
                    realmId = rs.getShort(4);
                    auction = rs.getInt(5);
                    version = rs.getInt(6);
                }
            }
            try {
                if (user == null) {
                    throw new Accounts.Refused(Accounts.Refusal.DENIED, issuer + "'s user is gone");
                }
                group = Math.max(group, allowed(c, user, group, issuer));
            } catch (Accounts.Refused r) {
                var _ = StaffAuctionRows.refused(c, id, r.getMessage());
                return null;
            }
            Live world = liveWorld(c, realmId);
            if (world == null) {
                var _ = StaffAuctionRows.refused(c, id, "world offline");
                return null;
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE staff_auction_ops SET world = ?, instance = ?, updated_at = now()"
                    + " WHERE request_id = ?::uuid")) {
                p.setInt(1, world.number());
                p.setLong(2, world.instance());
                p.setString(3, id);
                p.executeUpdate();
            }
            post(c, id, world.number(), issuer, group, auction, version, after);
            return null;
        });
        accounts.flush(after);
    }
}
