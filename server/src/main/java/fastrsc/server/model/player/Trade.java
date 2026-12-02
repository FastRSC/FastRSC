package fastrsc.server.model.player;

import fastrsc.server.protocol.Outbound;
import java.util.ArrayList;
import java.util.List;

/**
 * A player's side of a trade, upstream's {@code Trade} (model/entity/player/Trade.java): the recipient,
 * the two accept flags, whether the screen is open, and the offer, a twelve-slot container.
 */
public final class Trade {

    /** {@code ItemContainer}'s size for an offer (Trade.java:22). */
    public static final int OFFER_SLOTS = 12;

    private final Player player;
    public Player recipient;
    public boolean accepted;
    public boolean confirmAccepted;
    public boolean active;
    public final List<Item> offer = new ArrayList<>(OFFER_SLOTS);

    Trade(Player player) {
        this.player = player;
    }

    /**
     * {@code Trade.resetAll} (Trade.java:60-80): the other side reset too while it still points back,
     * unless the recipient is following someone, in which case this side keeps its recipient; the close
     * sent when the screen was open.
     */
    public void resetAll() {
        if (recipient != null && !recipient.isFollowing()) {
            Player other = recipient;
            recipient = null;
            if (other.trade.recipient == player) {
                other.trade.resetAll();
            }
        }
        if (active) {
            player.send(new Outbound.TradeClose());
        }
        active = false;
        accepted = false;
        confirmAccepted = false;
        offer.clear();
    }

    /** {@code ItemContainer.countId}: every offered stack of the id, noted or not (ItemContainer.java:66-84). */
    public int countOffered(int id) {
        long count = 0;
        for (Item i : offer) {
            if (i.id == id) {
                count += i.amount;
                if (count > Integer.MAX_VALUE) {
                    return Integer.MAX_VALUE;
                }
            }
        }
        return (int) count;
    }
}
