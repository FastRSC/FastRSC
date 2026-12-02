package fastrsc.server.market;

import fastrsc.server.CheckResult;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * Where a realm's auction house persists: upstream's {@code auctions} and {@code expired_auctions}
 * (database/sqlite/addons/add_auctionhouse.sqlite), shared by every world of the realm (docs/auction-house.md). Each
 * operation that moves items is one transaction of the rows it changes and its player's character, decided on the rows
 * as read under their locks.
 */
public interface AuctionStore {

    /** An {@code auctions} row, with the count of its changes. */
    record Auction(int id, int itemId, int amount, int amountLeft, int price, int seller, String sellerName, String buyers,
            boolean soldOut, boolean cancelled, long time, int version) {}

    /** An {@code expired_auctions} row: something the auctioneer holds for a player to collect. */
    record Claim(int id, int playerId, int itemId, int amount, long time, long claimTime, boolean claimed, String explanation,
            int version) {}

    record Tables(List<Auction> auctions, List<Claim> claims) {}

    /**
     * An operation, decided by the store on the rows it reads under their locks. {@code key} is the asking world's and
     * names the operation to {@link #auctionLanded}.
     */
    sealed interface Op permits Buy, Sell, Cancel, Collect, Remove, Return {
        long key();
    }

    /**
     * {@code amount} of the listing for {@code price} coins, its {@link #share}, as the buyer's world decided on its rows;
     * the seller's claim of the coins and the listing's {@code buyers} entry (BuyMarketItemTask.java:95-101) name
     * {@code itemName} and the buyer.
     */
    record Buy(long key, int auction, int buyer, String buyerName, int amount, int price, long nowSec, String itemName)
            implements Op {}

    /** The most characters a listing's {@code buyers} keeps. */
    int BUYERS_KEPT = 2000;

    /**
     * {@code buyers} with the purchase's entry appended (BuyMarketItemTask.java:96-98), its oldest entries dropped past
     * {@link #BUYERS_KEPT} characters. Upstream's grows by one entry a purchase without bound, and the whole row goes to
     * every world with each one. A deliberate deviation (design §2, D-auction-bounds).
     */
    static String appendBuyer(String buyers, String entry) {
        String all = buyers.isEmpty() ? entry : buyers + ", \n" + entry;
        if (all.length() <= BUYERS_KEPT) {
            return all;
        }
        int cut = all.indexOf(", \n", all.length() - BUYERS_KEPT);
        return cut < 0 ? entry : all.substring(cut + 3);
    }

    /**
     * What {@code amount} of a listing of {@code amountLeft} at {@code price} costs: its share of the price, rounded up,
     * which the listing's price then loses. A whole listing costs its price, an item never nothing, and parts bought in
     * any order add up to the price. Upstream charges the amount times the price over what is left, rounded down, and
     * prices what is left at that (BuyMarketItemTask.java:52-53, :100-101): a listing priced below its amount sells for
     * nothing, and a first buy of one fixes the rounded-down price for the rest. A deliberate deviation (design §2, D-auction-price-share).
     */
    static int share(int price, int amount, int amountLeft) {
        return (int) (((long) price * amount + amountLeft - 1) / amountLeft);
    }

    /** A new listing under the realm's next id. */
    record Sell(long key, int itemId, int amount, int price, int seller, String sellerName, long time) implements Op {}

    /** The listing cancelled with {@code amountLeft} left, as the canceller's world read it. */
    record Cancel(long key, int auction, int amountLeft) implements Op {}

    /** The player's claims marked claimed at {@code claimTime} (wall ms, PlayerCollectItemsTask.java:49). */
    record Collect(long key, int player, List<Integer> claims, long claimTime) implements Op {}

    /** The listing sold out with a claim of what is left for its seller: a moderator's removal, or its expiry. */
    record Remove(long key, int auction, String explanation, long nowSec) implements Op {}

    /** Claims for the player of what it was owed and has no room for, an item id and an amount each. */
    record Return(long key, int player, List<Integer> itemIds, List<Integer> amounts, long nowSec, String explanation) implements Op {}

    /** The rows an operation wrote, as committed. */
    record Answer(List<Auction> auctions, List<Claim> claims) {
        public static final Answer NONE = new Answer(List.of(), List.of());
    }

    /** An operation the rows as read refused: why, and those rows, for the asking world to decide on again. */
    final class Refused extends RuntimeException {
        private static final long serialVersionUID = 1L;

        public enum Why {
            /** The listing is gone or sold out. */
            GONE,
            /** The buyer is the seller. */
            OWN,
            /** The listing or the claims are not as the asking world read them. */
            CHANGED
        }

        private final Why why;
        private final transient Answer rows;

        public Refused(Why why, Answer rows) {
            super("refused: " + why);
            this.why = why;
            this.rows = rows;
        }

        public Why why() {
            return why;
        }

        public Answer rows() {
            return rows;
        }
    }

    /** Both tables of the realm, each in id order. */
    @CheckResult
    CompletableFuture<Tables> loadAuctions();

    /**
     * {@code op} with {@code rows} in one transaction, after each character's earlier writes: the first its player as it
     * stands after the operation, the rest the players its saves go with (its joint's other members, docs/item-integrity.md
     * §14), each with the hand-overs it carries; none for an operation that moves nothing of a character's. Fails with
     * {@link Refused}, written nothing; with {@code SessionLost} for the player, written nothing of it; otherwise it may
     * or may not have landed ({@link #auctionLanded}).
     */
    @CheckResult
    Submitted auction(Op op, List<fastrsc.server.persist.CharacterStore.ToSave> rows);

    /**
     * What {@link #auction} was asked: the operation's answer, and each row's write in the order given. A row whose
     * player's session was lost, the operation's own player's apart, is left out of a transaction that lands: its write
     * fails with {@code SessionLost} before the answer completes.
     */
    record Submitted(CompletableFuture<Answer> answer, List<CompletableFuture<Void>> rows) {}

    /**
     * Whether the operation {@code key}, the last asked for the character and answered with the database out of reach,
     * landed: told from the mark its transaction writes, read under the character's row lock, as an unanswered save is
     * told from what is stored under it (docs/item-integrity.md §12). Fails while the database is still out of reach.
     */
    @CheckResult
    CompletableFuture<Boolean> auctionLanded(long characterId, long key);
}
