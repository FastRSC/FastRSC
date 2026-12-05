package fastrsc.server.market;

import fastrsc.server.model.player.Item;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;

/**
 * A player's auction house operation from its request to its settled answer (docs/auction-house.md §2), and what the
 * player paid into it, held aside: out of every container, written by no save. While a player has one its saves wait
 * ({@code Logins}), and its other auction operations, and those of the players whose saves go with its, queue behind it.
 */
public final class Escrow {

    final AuctionStore.Op op;
    /** The player's containers as the operation's transaction writes them; null for the player's as they stand when asked. */
    final List<Item> inventory;
    final List<Item> bank;
    /** The operation's own hand-overs, on its player's row: never given back, as they happen only if it lands. */
    final List<fastrsc.server.persist.Handover> own = new ArrayList<>();
    /** The players whose rows it wrote, its own first, and the hand-overs each carried, taken from it. */
    final List<fastrsc.server.model.player.Player> with = new ArrayList<>();
    final List<List<fastrsc.server.persist.Handover>> rides = new ArrayList<>();
    /** What the player paid, out of its inventory, and the slot each was taken from. */
    final List<Item> held = new ArrayList<>();
    final List<Integer> slots = new ArrayList<>();
    /** What waits for it to be settled, in order. */
    final ArrayDeque<Runnable> waiting = new ArrayDeque<>();

    Consumer<AuctionStore.Answer> landed = a -> {};
    Consumer<AuctionStore.Refused> refused = r -> {};
    /** Not landed: the store took nothing, or said of a lost answer that it did not land. */
    Runnable failed = () -> {};
    /** Takes the paid side into {@link #held} if it is not yet: an unknown answer must keep it from being spent. */
    Runnable hold = () -> {};

    /** Null until asked: it may wait for another's operation to settle first. */
    CompletableFuture<AuctionStore.Answer> asked;
    /** Each of its rows' writes, in the order of {@link #with}. */
    final List<CompletableFuture<Void>> written = new ArrayList<>();
    /** Its number in the audit log, as a joint save's cluster's. */
    long cluster;
    /** A return to claims: on a failure its items stay held and it is asked again, never given back. */
    boolean retries;
    /** A return the store failed, held until it is asked again at {@link #settleAt}. */
    boolean retry;
    /** The answer was lost: whether it landed is asked of the store until it says. */
    boolean unknown;
    boolean settling;
    long settleAt;
    /** Settled: its answer applied. */
    boolean done;

    Escrow(AuctionStore.Op op, List<Item> inventory, List<Item> bank) {
        this.op = op;
        this.inventory = inventory;
        this.bank = bank;
    }

    /** What the player has held here, for a count of its items. */
    public List<Item> held() {
        return List.copyOf(held);
    }
}
