package fastrsc.server.model.player;

import fastrsc.server.protocol.Outbound;
import java.util.ArrayList;
import java.util.List;

/**
 * A player's side of a duel, upstream's {@code Duel} (model/entity/player/Duel.java): the recipient, the four
 * options (no retreat, no magic, no prayer, no weapons), the two accept flags, whether the screens or the
 * fight are on, and the stake, a twelve-slot container.
 */
public final class Duel {

    /** {@code ItemContainer}'s size for a stake (Duel.java:31). */
    public static final int OFFER_SLOTS = 12;
    public static final int NO_RETREAT = 0;
    public static final int NO_MAGIC = 1;
    public static final int NO_PRAYER = 2;
    public static final int NO_WEAPONS = 3;

    private final Player player;
    public Player recipient;
    public final boolean[] options = new boolean[4];
    public boolean accepted;
    public boolean confirmAccepted;
    /** {@code isDuelActive}: the screens are open, or the fight is on. */
    public boolean active;
    public final List<Item> offer = new ArrayList<>(OFFER_SLOTS);

    Duel(Player player) {
        this.player = player;
    }

    /**
     * {@code Duel.resetAll} (Duel.java:127-148): the other side reset too while it still points back; the close
     * sent when the duel was active; the flags, the stake and the options cleared.
     */
    public void resetAll() {
        if (recipient != null) {
            Player other = recipient;
            recipient = null;
            if (other.duel.recipient == player) {
                other.duel.resetAll();
            }
        }
        if (active) {
            player.send(new Outbound.DuelClose());
        }
        active = false;
        accepted = false;
        confirmAccepted = false;
        offer.clear();
        clearOptions();
    }

    public void clearOptions() {
        java.util.Arrays.fill(options, false);
    }

    /** {@code isDueling} (Duel.java:212-214): active, and both sides past the confirm screen. */
    public boolean dueling() {
        return active && confirmAccepted && recipient != null && recipient.duel.confirmAccepted;
    }

    /** {@code ItemContainer.countId}: every staked stack of the id, noted or not (ItemContainer.java:66-84). */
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
