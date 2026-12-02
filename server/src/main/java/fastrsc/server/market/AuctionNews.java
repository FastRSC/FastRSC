package fastrsc.server.market;

import java.util.List;

/** What a realm's worlds tell each other of its auction house, at their tick boundaries (docs/auction-house.md §3). */
public sealed interface AuctionNews {

    String realm();

    /** The rows an operation wrote, as committed: to every world of the realm, its own among them. */
    record Rows(String realm, List<AuctionStore.Auction> auctions, List<AuctionStore.Claim> claims) implements AuctionNews {}

    /** A sale's lines for its seller (BuyMarketItemTask.java:89-91), to every other world: the seller's, if online, shows them. */
    record Sold(String realm, int seller, List<String> lines) implements AuctionNews {}
}
