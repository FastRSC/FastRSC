package fastrsc.server.persist;

/** A world's store: its characters, and its auction house's tables. */
public interface WorldStore extends CharacterStore, fastrsc.server.market.AuctionStore {}
