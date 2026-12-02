package fastrsc.server.market;

/**
 * Upstream's {@code MarketItem} (content/market/MarketItem.java): one auction as the market's cache and its
 * tasks hold it, a copy of its row. {@code seller} is the seller's database id, {@code time} wall seconds.
 */
public final class Listing {

    /** {@code MarketItem.TIME_LIMIT}, in seconds: no auction expires (MarketItem.java:4-6). */
    static final long TIME_LIMIT = Integer.MAX_VALUE;

    int auctionId;
    final int catalogId;
    final int amount;
    int amountLeft;
    int price;
    final int seller;
    final String sellerName;
    String buyers;
    final long time;

    Listing(int auctionId, int catalogId, int amount, int amountLeft, int price, int seller, String sellerName, String buyers,
            long time) {
        this.auctionId = auctionId;
        this.catalogId = catalogId;
        this.amount = amount;
        this.amountLeft = amountLeft;
        this.price = price;
        this.seller = seller;
        this.sellerName = sellerName;
        this.buyers = buyers;
        this.time = time;
    }

    public int auctionId() {
        return auctionId;
    }

    public int catalogId() {
        return catalogId;
    }

    public int amountLeft() {
        return amountLeft;
    }

    public int price() {
        return price;
    }

    public int seller() {
        return seller;
    }

    public String sellerName() {
        return sellerName;
    }

    /**
     * {@code MarketItem.getHoursLeft} (MarketItem.java:62-71, on wall time): whole hours to the
     * expiry, 0 once past it. The open packet writes it as a byte, so it wraps there.
     */
    int hoursLeft(long nowMs) {
        long diff = time + TIME_LIMIT - nowMs / 1000;
        if (diff < 0) {
            return 0;
        }
        return (int) (diff / 60 / 60);
    }

    /** {@code MarketItem.hasExpired} (MarketItem.java:105-107). */
    boolean hasExpired(long nowMs) {
        return hoursLeft(nowMs) <= 0;
    }
}
