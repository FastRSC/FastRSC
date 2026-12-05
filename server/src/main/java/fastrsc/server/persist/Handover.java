package fastrsc.server.persist;

/**
 * An item passed from one character to another, for the store to keep with the save of the one that took it
 * (docs/item-integrity.md §14.6).
 *
 * @param pass the save pass it happened before ({@code GameWorld.savePass})
 * @param pair the number its two sides share in the world's audit log: the trade's, the ground item's, the shop
 *     sale's, the auction's
 * @param giver the character id of who gave
 * @param taker the character id of who took
 * @param amount how many, above zero
 * @param cause what it was, as the audit log names it ({@code fastrsc.server.audit.AuditLog})
 * @param timeMs the wall clock then, epoch ms
 */
public record Handover(long pass, long pair, long giver, long taker, int item, boolean noted, long amount, String cause, long timeMs) {}
