package fastrsc.backbone.store;

import fastrsc.server.market.AuctionStore;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;

/**
 * The {@code staff_auction_ops} rows' answers (docs/staff-pages.md, Auction house): each written only while the request is
 * still pending, so a request is answered once whatever repeats it. One made writes its staff row in the same statement,
 * in the removal's transaction.
 */
public final class StaffAuctionRows {

    /** The staff row's action of a listing deleted. */
    public static final String ACTION = "auction_delete";

    private StaffAuctionRows() {}

    /**
     * The request {@code requestId} made, the listing {@code a} as locked before its removal and {@code back} the claim it
     * gave its seller, with its staff row, both naming the world instance {@code instance} that made it: false, and nothing
     * written, when it is no longer pending, or names another listing or realm.
     */
    static boolean made(Connection c, short realmId, long instance, String requestId, AuctionStore.Auction a, AuctionStore.Claim back)
            throws SQLException {
        try (PreparedStatement p = c.prepareStatement("WITH u AS (UPDATE staff_auction_ops SET status = 'applied', result = ?,"
                + " world = coalesce((SELECT number FROM worlds WHERE instance = ?), world), instance = ?, updated_at = now() WHERE request_id = ?::uuid AND realm = ? AND auction_id = ? AND status = 'pending'"
                + " RETURNING request_id, world, issuer_name, issuer_user)"
                + " INSERT INTO staff_actions (world, account_id, issuer, issuer_user_id, action, detail)"
                + " SELECT coalesce(u.world, 0), (SELECT ch.account_id FROM characters ch WHERE ch.id = ?), u.issuer_name, u.issuer_user,"
                + " '" + ACTION + "', jsonb_build_object('request', u.request_id, 'realm', (SELECT name FROM realms WHERE id = ?::smallint),"
                + " 'item', ?::int, 'amount', ?::int, 'price', ?::int, 'seller', ?::text, 'result', ?::text) FROM u")) {
            String line = "Item has been removed from Auctions. Returned to collections for: " + a.sellerName();
            int i = 0;
            p.setString(++i, line);
            p.setLong(++i, instance);
            p.setLong(++i, instance);
            p.setString(++i, requestId);
            p.setShort(++i, realmId);
            p.setInt(++i, a.id());
            p.setLong(++i, a.seller());
            p.setShort(++i, realmId);
            p.setInt(++i, a.itemId());
            p.setInt(++i, back.amount());
            p.setInt(++i, a.price());
            p.setString(++i, a.sellerName());
            p.setString(++i, line);
            return p.executeUpdate() == 1;
        }
    }

    /** The request {@code requestId} refused with {@code line}; false when it is no longer pending. */
    public static boolean refused(Connection c, String requestId, String line) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE staff_auction_ops SET status = 'refused', result = ?, updated_at = now()"
                + " WHERE request_id = ?::uuid AND status = 'pending'")) {
            p.setString(1, line);
            p.setString(2, requestId);
            return p.executeUpdate() == 1;
        }
    }
}
