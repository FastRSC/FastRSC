package fastrsc.backbone.store;

import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.market.AuctionNews;
import fastrsc.server.market.AuctionStore;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;

/**
 * An auction house operation's rows, in the transaction that writes its character (docs/auction-house.md §2), a
 * deliberate deviation (design §2, D-auction-operations). Each row the operation decides on is read under its lock, the
 * operation refused when they are not as its world read them, and the rows it writes posted to every world of the
 * realm in the same transaction, a deliberate deviation (design §2, D-auction-shared).
 */
public final class AuctionOps {

    /** Posts {@code m} in {@code c}'s transaction, or keeps it in {@code after} for once it has committed. */
    interface Post {
        void post(Connection c, List<Message> after, Message m);
    }

    private final String realm;
    private final short realmId;
    private final long instance;
    private final Post post;

    AuctionOps(String realm, short realmId, long instance, Post post) {
        this.realm = realm;
        this.realmId = realmId;
        this.instance = instance;
        this.post = post;
    }

    /** {@code op}, and for {@code character} (-1 for none) the mark that tells a lost answer's world it landed. */
    AuctionStore.Answer apply(Connection c, AuctionStore.Op op, long character, List<Message> after) throws SQLException {
        if (character >= 0) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO auction_marks (character_id, instance, op_key) VALUES (?, ?, ?)"
                    + " ON CONFLICT (character_id) DO UPDATE SET instance = excluded.instance, op_key = excluded.op_key")) {
                p.setLong(1, character);
                p.setLong(2, instance);
                p.setLong(3, op.key());
                p.executeUpdate();
            }
        }
        AuctionStore.Answer a = switch (op) {
            case AuctionStore.Buy b -> buy(c, b, after);
            case AuctionStore.Sell s -> sell(c, s);
            case AuctionStore.Cancel x -> cancel(c, x);
            case AuctionStore.Collect k -> collect(c, k);
            case AuctionStore.Remove r -> remove(c, r);
            case AuctionStore.Return r -> returned(c, r);
        };
        post.post(c, after, rows(realm, a));
        return a;
    }

    /** The rows an operation or an import wrote, to every world of the realm, the writer's own among them. */
    public static Message rows(String realm, AuctionStore.Answer a) {
        return Message.of(Message.ALL_WORLDS, Wire.AUCTION, Wire.auction(new AuctionNews.Rows(realm, a.auctions(), a.claims())));
    }

    /** BuyMarketItemTask.java:48-108, on the listing as locked. */
    private AuctionStore.Answer buy(Connection c, AuctionStore.Buy b, List<Message> after) throws SQLException {
        AuctionStore.Auction a = locked(c, b.auction());
        if (a == null || a.soldOut() || a.amountLeft() <= 0) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.GONE, answer(a));
        }
        if (a.seller() == b.buyer()) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.OWN, answer(a));
        }
        if (b.amount() <= 0 || b.amount() > a.amountLeft() || AuctionStore.share(a.price(), b.amount(), a.amountLeft()) != b.price()) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.CHANGED, answer(a));
        }
        int price = b.price();
        int left = a.amountLeft() - b.amount();
        String entry = "[" + b.nowSec() + ": " + b.buyerName() + ": x" + b.amount() + "]";
        String buyers = AuctionStore.appendBuyer(a.buyers(), entry);
        AuctionStore.Auction sold = new AuctionStore.Auction(a.id(), a.itemId(), a.amount(), left, a.price() - price, a.seller(),
                a.sellerName(), buyers, left == 0, a.cancelled(), a.time(), a.version() + 1);
        update(c, sold);
        AuctionStore.Claim coins = claim(c, a.seller(), 10, price, b.nowSec(),
                "Sold " + b.itemName() + "(" + a.itemId() + ") x" + b.amount() + " for " + price + "gp");
        post.post(c, after, Message.of(Message.EVERY_WORLD, Wire.AUCTION, Wire.auction(new AuctionNews.Sold(realm, a.seller(), List.of(
                "@gre@[Auction House]@lre@ " + b.amount() + "x " + b.itemName() + "@whi@ has been sold!",
                "@gre@[Auction House]@whi@ You can collect your earnings from a bank.")))));
        return new AuctionStore.Answer(List.of(sold), List.of(coins));
    }

    /** NewMarketItemTask.java:114, under the realm's next id. */
    private AuctionStore.Answer sell(Connection c, AuctionStore.Sell s) throws SQLException {
        int id = nextIds(c, realmId, 1, 0)[0];
        AuctionStore.Auction a = new AuctionStore.Auction(id, s.itemId(), s.amount(), s.amount(), s.price(), s.seller(), s.sellerName(), "",
                false, false, s.time(), 1);
        try (PreparedStatement p = c.prepareStatement("INSERT INTO auctions (realm, id, item_id, amount, amount_left, price, seller,"
                + " seller_name, buyers, sold_out, cancelled, time_ws, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
            p.setShort(1, realmId);
            p.setInt(2, a.id());
            p.setInt(3, a.itemId());
            p.setInt(4, a.amount());
            p.setInt(5, a.amountLeft());
            p.setInt(6, a.price());
            p.setInt(7, a.seller());
            p.setString(8, a.sellerName());
            p.setString(9, a.buyers());
            p.setBoolean(10, a.soldOut());
            p.setBoolean(11, a.cancelled());
            p.setLong(12, a.time());
            p.setInt(13, a.version());
            p.executeUpdate();
        }
        return new AuctionStore.Answer(List.of(a), List.of());
    }

    /** CancelMarketItemTask.java:45-53, {@code cancelAuction} (GameDatabase.java:691-694). */
    private AuctionStore.Answer cancel(Connection c, AuctionStore.Cancel x) throws SQLException {
        AuctionStore.Auction a = locked(c, x.auction());
        if (a == null || a.soldOut()) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.GONE, answer(a));
        }
        if (a.amountLeft() != x.amountLeft()) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.CHANGED, answer(a));
        }
        AuctionStore.Auction cancelled = new AuctionStore.Auction(a.id(), a.itemId(), a.amount(), a.amountLeft(), a.price(), a.seller(),
                a.sellerName(), a.buyers(), true, true, a.time(), a.version() + 1);
        update(c, cancelled);
        return new AuctionStore.Answer(List.of(cancelled), List.of());
    }

    /** PlayerCollectItemsTask.java:52-53, {@code collectItems} (GameDatabase.java:673-676): every claim the player's and unclaimed. */
    private AuctionStore.Answer collect(Connection c, AuctionStore.Collect k) throws SQLException {
        List<AuctionStore.Claim> claims = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id, character_id, item_id, amount, time_ws, claim_ws, claimed, explanation,"
                + " version FROM auction_claims WHERE realm = ? AND id = ANY (?) ORDER BY id FOR UPDATE")) {
            p.setShort(1, realmId);
            p.setArray(2, c.createArrayOf("integer", k.claims().toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    claims.add(claim(rs));
                }
            }
        }
        boolean all = claims.size() == k.claims().size();
        for (AuctionStore.Claim x : claims) {
            all &= x.playerId() == k.player() && !x.claimed();
        }
        if (!all) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.CHANGED, new AuctionStore.Answer(List.of(), claims));
        }
        List<AuctionStore.Claim> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("UPDATE auction_claims SET claimed = true, claim_ws = ?, version = ?"
                + " WHERE realm = ? AND id = ?")) {
            for (AuctionStore.Claim x : claims) {
                AuctionStore.Claim done = new AuctionStore.Claim(x.id(), x.playerId(), x.itemId(), x.amount(), x.time(), k.claimTime(), true,
                        x.explanation(), x.version() + 1);
                p.setLong(1, done.claimTime());
                p.setInt(2, done.version());
                p.setShort(3, realmId);
                p.setInt(4, done.id());
                p.addBatch();
                out.add(done);
            }
            p.executeBatch();
        }
        return new AuctionStore.Answer(List.of(), out);
    }

    /**
     * A listing taken off by a moderator's delete or an expiry: sold out, what is left a claim of its seller's. An
     * expiry's claim is what is left, a deliberate deviation (design §2, U168).
     */
    private AuctionStore.Answer remove(Connection c, AuctionStore.Remove r) throws SQLException {
        AuctionStore.Auction a = locked(c, r.auction());
        if (a == null || a.soldOut()) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.GONE, answer(a));
        }
        if (r.version() >= 0 && a.version() != r.version()) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.CHANGED, answer(a));
        }
        AuctionStore.Auction gone = new AuctionStore.Auction(a.id(), a.itemId(), a.amount(), a.amountLeft(), a.price(), a.seller(),
                a.sellerName(), a.buyers(), true, a.cancelled(), a.time(), a.version() + 1);
        update(c, gone);
        AuctionStore.Claim back = claim(c, a.seller(), a.itemId(), a.amountLeft(), r.nowSec(), r.explanation());
        // A website's request is made in this transaction or not at all: one already answered (made by an earlier delivery,
        // or refused meanwhile) refuses the removal, which then writes nothing.
        if (r.staffRequest() != null && !StaffAuctionRows.made(c, realmId, instance, r.staffRequest(), a, back)) {
            throw new AuctionStore.Refused(AuctionStore.Refused.Why.GONE, answer(a));
        }
        return new AuctionStore.Answer(List.of(gone), List.of(back));
    }

    /** What the player had no room for, a claim of each. */
    private AuctionStore.Answer returned(Connection c, AuctionStore.Return r) throws SQLException {
        List<AuctionStore.Claim> out = new ArrayList<>();
        for (int i = 0; i < r.itemIds().size(); i++) {
            out.add(claim(c, r.player(), r.itemIds().get(i), r.amounts().get(i), r.nowSec(), r.explanation()));
        }
        return new AuctionStore.Answer(List.of(), out);
    }

    private static AuctionStore.Answer answer(AuctionStore.Auction a) {
        return a == null ? AuctionStore.Answer.NONE : new AuctionStore.Answer(List.of(a), List.of());
    }

    private AuctionStore.Auction locked(Connection c, int id) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id, item_id, amount, amount_left, price, seller, seller_name, buyers,"
                + " sold_out, cancelled, time_ws, version FROM auctions WHERE realm = ? AND id = ? FOR UPDATE")) {
            p.setShort(1, realmId);
            p.setInt(2, id);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? auction(rs) : null;
            }
        }
    }

    private void update(Connection c, AuctionStore.Auction a) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE auctions SET amount_left = ?, price = ?, buyers = ?, sold_out = ?,"
                + " cancelled = ?, version = ? WHERE realm = ? AND id = ?")) {
            p.setInt(1, a.amountLeft());
            p.setInt(2, a.price());
            p.setString(3, a.buyers());
            p.setBoolean(4, a.soldOut());
            p.setBoolean(5, a.cancelled());
            p.setInt(6, a.version());
            p.setShort(7, realmId);
            p.setInt(8, a.id());
            p.executeUpdate();
        }
    }

    /** {@code addExpiredAuction} (GameDatabase.java:640-656): the explanation without apostrophes, under the realm's next id. */
    private AuctionStore.Claim claim(Connection c, int player, int itemId, int amount, long nowSec, String explanation) throws SQLException {
        int id = nextIds(c, realmId, 0, 1)[1];
        AuctionStore.Claim k = new AuctionStore.Claim(id, player, itemId, amount, nowSec, 0, false, explanation.replaceAll("'", ""), 1);
        insertClaim(c, realmId, k);
        return k;
    }

    /** A claim row as it stands. */
    public static void insertClaim(Connection c, short realmId, AuctionStore.Claim k) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO auction_claims (realm, id, character_id, item_id, amount, time_ws,"
                + " claim_ws, claimed, explanation, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
            p.setShort(1, realmId);
            p.setInt(2, k.id());
            p.setInt(3, k.playerId());
            p.setInt(4, k.itemId());
            p.setInt(5, k.amount());
            p.setLong(6, k.time());
            p.setLong(7, k.claimTime());
            p.setBoolean(8, k.claimed());
            p.setString(9, k.explanation());
            p.setInt(10, k.version());
            p.executeUpdate();
        }
    }

    /**
     * The realm's next {@code auctions} ids, then its next {@code claims}, from {@code auction_book} under its row's lock:
     * one past the largest ever given, upstream's {@code AUTOINCREMENT}. A realm's first takes one past the largest its
     * tables hold.
     */
    public static int[] nextIds(Connection c, short realmId, int auctions, int claims) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO auction_book (realm, next_auction, next_claim)"
                + " SELECT ?, coalesce((SELECT max(id) FROM auctions WHERE realm = ?), 0) + 1,"
                + " coalesce((SELECT max(id) FROM auction_claims WHERE realm = ?), 0) + 1 ON CONFLICT (realm) DO NOTHING")) {
            p.setShort(1, realmId);
            p.setShort(2, realmId);
            p.setShort(3, realmId);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE auction_book SET next_auction = next_auction + ?, next_claim = next_claim + ?"
                + " WHERE realm = ? RETURNING next_auction - ?, next_claim - ?")) {
            p.setInt(1, auctions);
            p.setInt(2, claims);
            p.setShort(3, realmId);
            p.setInt(4, auctions);
            p.setInt(5, claims);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return new int[] {rs.getInt(1), rs.getInt(2)};
            }
        }
    }

    static AuctionStore.Auction auction(ResultSet rs) throws SQLException {
        return new AuctionStore.Auction(rs.getInt(1), rs.getInt(2), rs.getInt(3), rs.getInt(4), rs.getInt(5), rs.getInt(6), rs.getString(7),
                rs.getString(8), rs.getBoolean(9), rs.getBoolean(10), rs.getLong(11), rs.getInt(12));
    }

    static AuctionStore.Claim claim(ResultSet rs) throws SQLException {
        return new AuctionStore.Claim(rs.getInt(1), rs.getInt(2), rs.getInt(3), rs.getInt(4), rs.getLong(5), rs.getLong(6), rs.getBoolean(7),
                rs.getString(8), rs.getInt(9));
    }
}
