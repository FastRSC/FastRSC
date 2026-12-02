package fastrsc.backbone.testing;

import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Collection;
import java.util.Map;
import java.util.Properties;
import java.util.TreeMap;

/**
 * The auction house's conservation invariant (docs/auction-house.md §6): every item id counted wherever an item can be,
 * which no operation, race, lost answer, outage, death of a world or hop may change.
 * <ul>
 *   <li>{@link #stored}: what the database holds, every character's inventory, equipment and bank, every listing's
 *       amount left that is not sold out, and every claim not collected.
 *   <li>{@link #players} and {@link #house}: what running worlds hold, their players' containers and what each holds aside
 *       for an operation in flight ({@code Player.auction}), with the house as the database holds it. Exact once no
 *       operation is in flight.
 * </ul>
 * Notes count as their item: a purchase of several of an item that does not stack arrives as one note of them.
 */
public final class AuctionLedger {

    private AuctionLedger() {}

    /** Each item id's count in the database at {@code url}. */
    public static Map<Integer, Long> stored(String url) {
        Map<Integer, Long> out = new TreeMap<>();
        try (Connection c = connect(url); Statement s = c.createStatement()) {
            add(out, s, "SELECT u.i, sum(u.a) FROM characters c, unnest(c.inv_item, c.inv_amount) u (i, a) GROUP BY 1");
            add(out, s, "SELECT u.i, sum(u.a) FROM characters c, unnest(c.eq_item, c.eq_amount) u (i, a) GROUP BY 1");
            add(out, s, "SELECT u.i, sum(u.a) FROM character_banks b, unnest(b.item, b.amount) u (i, a) GROUP BY 1");
            add(out, s, house());
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return out;
    }

    /**
     * Each item id's count across {@code players}, as their world holds them, read on its game thread: their containers
     * and what each holds aside for an operation in flight. With {@link #house} and every world's players, what is live.
     */
    public static Map<Integer, Long> players(Collection<Player> players) {
        Map<Integer, Long> out = new TreeMap<>();
        for (Player p : players) {
            for (Item i : p.inventory) {
                out.merge(i.id, (long) i.amount, Long::sum);
            }
            for (Item i : p.equipment) {
                if (i != null) {
                    out.merge(i.id, (long) i.amount, Long::sum);
                }
            }
            for (Item i : p.bank) {
                out.merge(i.id, (long) i.amount, Long::sum);
            }
            if (p.auction != null) {
                for (Item i : p.auction.held()) {
                    out.merge(i.id, (long) i.amount, Long::sum);
                }
            }
        }
        return out;
    }

    /** Each item id's count in the stored containers of the characters of these account names (case aside). */
    public static Map<Integer, Long> characters(String url, Collection<String> names) {
        Map<Integer, Long> out = new TreeMap<>();
        if (names.isEmpty()) {
            return out;
        }
        StringBuilder in = new StringBuilder();
        for (String n : names) {
            in.append(in.isEmpty() ? "" : ", ").append('\'').append(n.toLowerCase(java.util.Locale.ROOT).replace("'", "''")).append('\'');
        }
        String named = " WHERE lower(acc.username) IN (" + in + ") GROUP BY 1";
        try (Connection c = connect(url); Statement s = c.createStatement()) {
            add(out, s, "SELECT u.i, sum(u.a) FROM characters c JOIN accounts acc ON acc.id = c.account_id,"
                    + " unnest(c.inv_item, c.inv_amount) u (i, a)" + named);
            add(out, s, "SELECT u.i, sum(u.a) FROM characters c JOIN accounts acc ON acc.id = c.account_id,"
                    + " unnest(c.eq_item, c.eq_amount) u (i, a)" + named);
            add(out, s, "SELECT u.i, sum(u.a) FROM characters c JOIN accounts acc ON acc.id = c.account_id"
                    + " JOIN character_banks b ON b.character_id = c.id, unnest(b.item, b.amount) u (i, a)" + named);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return out;
    }

    /** Each item id's count in the house as the database at {@code url} holds it: listings not sold out, claims not collected. */
    public static Map<Integer, Long> house(String url) {
        Map<Integer, Long> out = new TreeMap<>();
        try (Connection c = connect(url); Statement s = c.createStatement()) {
            add(out, s, house());
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return out;
    }

    /** The counts of every map, added. */
    @SafeVarargs
    public static Map<Integer, Long> sum(Map<Integer, Long>... maps) {
        Map<Integer, Long> out = new TreeMap<>();
        for (Map<Integer, Long> m : maps) {
            m.forEach((k, v) -> out.merge(k, v, Long::sum));
        }
        out.values().removeIf(v -> v == 0);
        return out;
    }

    /** Fails naming every item id whose count moved, with {@code what} for the step. */
    public static void same(Map<Integer, Long> before, Map<Integer, Long> after, String what) {
        Map<Integer, String> moved = new TreeMap<>();
        java.util.Set<Integer> ids = new java.util.TreeSet<>(before.keySet());
        ids.addAll(after.keySet());
        for (int id : ids) {
            long b = before.getOrDefault(id, 0L);
            long a = after.getOrDefault(id, 0L);
            if (a != b) {
                moved.put(id, b + " -> " + a);
            }
        }
        if (!moved.isEmpty()) {
            throw new AssertionError(what + ": items not conserved, by id: " + moved);
        }
    }

    private static String house() {
        return "SELECT item_id, sum(amount_left) FROM auctions WHERE NOT sold_out GROUP BY 1"
                + " UNION ALL SELECT item_id, sum(amount) FROM auction_claims WHERE NOT claimed GROUP BY 1";
    }

    private static void add(Map<Integer, Long> out, Statement s, String sql) throws SQLException {
        try (ResultSet rs = s.executeQuery(sql)) {
            while (rs.next()) {
                long n = rs.getLong(2);
                if (n != 0) {
                    out.merge(rs.getInt(1), n, Long::sum);
                }
            }
        }
    }

    private static Connection connect(String url) throws SQLException {
        Properties p = new Properties();
        p.setProperty("user", TestPostgres.USER);
        return DriverManager.getConnection(url, p);
    }
}
