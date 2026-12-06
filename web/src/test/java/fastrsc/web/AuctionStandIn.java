package fastrsc.web;

import fastrsc.backbone.WorldNode;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.market.AuctionStore;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletionException;
import java.util.concurrent.atomic.AtomicLong;

/**
 * A world of a realm for a website test, live and taking the website's staff deletes of auction listings: registered as
 * an instance of its number, its heartbeat beating, each delete posted for it made by its store's removal, as the game's
 * world makes one, its refusal the world's line for it. It reads the requests from the database rather than the bus; the
 * game's own handling of the order is the backbone's tests' ({@code StaffAuctionsTest}).
 */
final class AuctionStandIn implements AutoCloseable {

    private final WorldNode node;
    private final PgCharacterStore store;
    private final Thread loop;
    private final AtomicLong keys = new AtomicLong(1);
    private volatile boolean stopped;

    AuctionStandIn(WebFixture f, int number, String realm) {
        node = f.operator.deployment().register(number, "Stand-in " + number, realm, true);
        node.startHeartbeat(Duration.ofMillis(500));
        store = new PgCharacterStore(node, new PgCharacterStore.RealmDefaults(216, 451, new int[18], new int[18]), 1);
        loop = Thread.ofVirtual().name("stand-in " + number).start(this::run);
    }

    private record Asked(String request, int auction, int version, String issuer) {}

    private void run() {
        while (!stopped) {
            try {
                for (Asked a : pending()) {
                    AuctionStore.Remove r = new AuctionStore.Remove(keys.getAndIncrement(), a.auction(), "Removed by " + a.issuer(),
                            System.currentTimeMillis() / 1000, a.version(), a.request());
                    try {
                        store.auction(r, List.of()).answer().join();
                    } catch (CompletionException e) {
                        if (e.getCause() instanceof AuctionStore.Refused why) {
                            store.staffRefused(a.request(), why.why() == AuctionStore.Refused.Why.CHANGED ? "The listing has changed"
                                    : "This item is sold out!").join();
                        } else {
                            throw e;
                        }
                    }
                }
                Thread.sleep(100);
            } catch (InterruptedException e) {
                return;
            } catch (RuntimeException e) {
                if (!stopped) {
                    throw e;
                }
            }
        }
    }

    private List<Asked> pending() {
        return node.db().snapshot(c -> {
            List<Asked> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT request_id::text, auction_id, version, issuer_name FROM staff_auction_ops"
                    + " WHERE status = 'pending' AND world = ? AND instance = ?")) {
                p.setInt(1, node.number());
                p.setLong(2, node.instance());
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new Asked(rs.getString(1), rs.getInt(2), rs.getInt(3), rs.getString(4)));
                    }
                }
            }
            return out;
        });
    }

    /** A listing of the realm's, as a world's sale stores one: {@code id} the listing's, {@code seller} a character's id. */
    static void listing(Connection c, String realm, int id, int item, int amount, int price, long seller, String sellerName)
            throws Exception {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO auctions (realm, id, item_id, amount, amount_left, price, seller,"
                + " seller_name, buyers, sold_out, cancelled, time_ws) SELECT r.id, ?, ?, ?, ?, ?, ?, ?, '', false, false, 1 FROM realms r"
                + " WHERE r.name = ?")) {
            p.setInt(1, id);
            p.setInt(2, item);
            p.setInt(3, amount);
            p.setInt(4, amount);
            p.setInt(5, price);
            p.setLong(6, seller);
            p.setString(7, sellerName);
            p.setString(8, realm);
            p.executeUpdate();
        }
        c.commit();
    }

    @Override
    public void close() {
        stopped = true;
        loop.interrupt();
        try {
            loop.join();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        store.close();
        node.close();
    }
}
