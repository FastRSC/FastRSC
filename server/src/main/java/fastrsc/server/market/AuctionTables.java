package fastrsc.server.market;

import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;

/**
 * The realm's auction tables as this world knows them, on its game thread, answering the queries upstream sends to the
 * database (MySqlQueries.java:199-213, GameDatabase.java:640-750) at once. Rows come from the boot's load, from this
 * world's answers and from the other worlds' over the bus; each replaces the row of its id only when its version is
 * later, so rows arriving in any order leave the latest. Rows keep their id order, the order SQLite's table scan returns
 * them in, as no query sorts.
 */
final class AuctionTables {

    private final TreeMap<Integer, AuctionStore.Auction> auctions = new TreeMap<>();
    private final TreeMap<Integer, AuctionStore.Claim> claims = new TreeMap<>();
    /** The rows not sold out. */
    private int active;

    AuctionTables(AuctionStore.Tables loaded) {
        loaded.auctions().forEach(this::apply);
        loaded.claims().forEach(this::apply);
    }

    /** The row, unless this world holds a later one of its id; whether it was taken. */
    boolean apply(AuctionStore.Auction a) {
        AuctionStore.Auction held = auctions.get(a.id());
        if (held != null && held.version() >= a.version()) {
            return false;
        }
        auctions.put(a.id(), a);
        active += (a.soldOut() ? 0 : 1) - (held == null || held.soldOut() ? 0 : 1);
        return true;
    }

    boolean apply(AuctionStore.Claim c) {
        AuctionStore.Claim held = claims.get(c.id());
        if (held != null && held.version() >= c.version()) {
            return false;
        }
        claims.put(c.id(), c);
        return true;
    }

    /** The rows taken of {@code rows}, in their order. */
    List<AuctionStore.Auction> apply(AuctionStore.Answer rows) {
        List<AuctionStore.Auction> taken = new ArrayList<>();
        for (AuctionStore.Auction a : rows.auctions()) {
            if (apply(a)) {
                taken.add(a);
            }
        }
        rows.claims().forEach(this::apply);
        return taken;
    }

    /** {@code auctionCount}: the rows not sold out. */
    int auctionCount() {
        return active;
    }

    /** The seller's rows not sold out. */
    int listedBy(int seller) {
        return listedBy(seller, -1);
    }

    /** The seller's rows of the item id not sold out; of any item for -1. */
    int listedBy(int seller, int itemId) {
        int n = 0;
        for (AuctionStore.Auction a : auctions.values()) {
            if (!a.soldOut() && a.seller() == seller && (itemId < 0 || a.itemId() == itemId)) {
                n++;
            }
        }
        return n;
    }

    /** {@code getAuctionItems}: a fresh listing per row not sold out. */
    List<Listing> auctionItems() {
        List<Listing> out = new ArrayList<>();
        for (AuctionStore.Auction a : auctions.values()) {
            if (!a.soldOut()) {
                out.add(listing(a));
            }
        }
        return out;
    }

    /** {@code getAuctionItem}: a fresh listing of the row with that id, if it is not sold out; else null. */
    Listing auctionItem(int id) {
        AuctionStore.Auction a = auctions.get(id);
        return a == null || a.soldOut() ? null : listing(a);
    }

    static Listing listing(AuctionStore.Auction a) {
        return new Listing(a.id(), a.itemId(), a.amount(), a.amountLeft(), a.price(), a.seller(), a.sellerName(), a.buyers(), a.time());
    }

    /** {@code getCollectibleItems}: the player's unclaimed claims. */
    List<AuctionStore.Claim> collectibleItems(int playerId) {
        List<AuctionStore.Claim> out = new ArrayList<>();
        for (AuctionStore.Claim c : claims.values()) {
            if (c.playerId() == playerId && !c.claimed()) {
                out.add(c);
            }
        }
        return out;
    }
}
