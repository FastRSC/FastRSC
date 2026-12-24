package fastrsc.server.market;

import fastrsc.server.CheckResult;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.Handover;
import fastrsc.server.persist.HostedMemory;
import fastrsc.server.player.Items;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.concurrent.CompletableFuture;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.Supplier;

/**
 * Upstream's auction house ({@code content/market/Market.java} and its tasks), on a world with
 * {@code spawn_auction_npcs}, sharing its realm's house with every other world of the realm (docs/auction-house.md).
 * Packets and plugins queue tasks; the pass runs them between ticks on the game thread, before the pre-login pass and
 * the login executor (reference Server.java:940-947). The pass draws nothing; its dispatch context would be
 * ({@code tick:market}, world). A buyer's coins are tested and taken on the game thread with nothing between,
 * a deliberate deviation (design §2, U10).
 *
 * <p>Each task that moves items asks the store for one transaction of the rows and the player's character as it stands
 * after the task, a deliberate deviation (design §2, D-auction-operations). The player changes only once it has
 * committed; what it pays is held aside ({@link Escrow}) until then. Where the game thread waits for the store
 * (lockstep, test mode) the answer is there before the task goes on, so its bytes are upstream's; live, it comes at a
 * later drain, a deliberate deviation (design §2, D-auction-live).
 *
 * <p>Other worlds' operations reach this one's tables over the bus at its tick boundaries, and an operation decided on
 * rows another world has since changed is refused and decided once more on them, a
 * deliberate deviation (design §2, D-auction-shared).
 */
public final class Market {

    private static final int COINS = 10;
    private static final int MAX_INVENTORY = 30;
    /** Listings per 132 chunk (OpenMarketTask.java:31). */
    private static final int CHUNK = 200;
    /** How long a lost answer waits before the store is asked again whether it landed, in game time. */
    private static final long SETTLE_RETRY_MS = 2_000;
    /** Upstream's line for a task the database failed (BuyMarketItemTask.java:126, CancelMarketItemTask.java:70). */
    private static final String DATABASE = "@red@[Auction House - Error] % @whi@ There was a problem accessing the database % Please try again.";

    /** What an operation writes besides its rows: its player, and the players its saves go with. */
    public interface Rows {
        /** The player, then each other player online whose saves go with its (a trade's or a hand-over's, {@code Joint}). */
        List<Player> joined(Player p);

        /**
         * {@code p}'s character with these containers, made as a link's save makes one, with nothing done to the player,
         * and the hand-overs it carries, taken from it.
         */
        CharacterStore.ToSave operationRow(Player p, List<Item> inventory, List<Item> bank);

        /**
         * Whether a player {@code p}'s saves go with has left the world with its final save not yet answered: an operation
         * would store what {@code p} took from it before that player's final row is stored.
         */
        default boolean awaitsDeparture(Player p) {
            return false;
        }
    }

    private final GameWorld world;
    private final Items items;
    private final AuctionStore store;
    private final AuctionTables tables;
    private final Supplier<List<Player>> players;
    private final Consumer<Player> save;
    private final fastrsc.server.Handoff handoff;
    private final Rows rows;
    /** A world whose engine and copies disagree stops on it: one under the test capability or in lockstep. */
    private final boolean strict;
    /** {@code auction_max_listings}: the most listings a seller may have at once, 0 for any number. */
    private final int maxListings;
    /** {@code auction_max_listings_per_item}: the most listings of one item id a seller may have at once, 0 for any number. */
    private final int maxListingsPerItem;
    /** {@code staff_auction_delete}: a moderator's delete runs. */
    private final boolean staffDelete;
    /** Whether the realm's rows are to be read again, at most once a pass: a lost answer landed. */
    private boolean reloadWanted;
    private boolean reloading;

    /** {@code auctionItems}: the cache the open packets and the digest read. */
    private List<Listing> auctionItems = new ArrayList<>();
    private final ArrayDeque<Task> auctionTasks = new ArrayDeque<>();
    /** The tasks waiting for a final save of a player their player's saves go with ({@link Rows#awaitsDeparture}). */
    private final List<Task> departures = new ArrayList<>();
    private final ArrayDeque<Player> refreshRequests = new ArrayDeque<>();
    /** The players with an operation not yet settled, in the order they asked. */
    private final List<Player> inFlight = new ArrayList<>();
    private long lastCleanUp;
    private long keys;

    private record Task(Player player, Runnable work) {}

    /** The engine's containers are not the ones the operation's transaction wrote: in lockstep and test mode, fatal. */
    static final class Mismatch extends IllegalStateException {
        private static final long serialVersionUID = 1L;

        Mismatch(String why) {
            super(why);
        }
    }

    /**
     * @param players the world list, by server index ({@code World.getPlayers})
     * @param save {@code Player.save}: a save queued for the next between-ticks pass
     * @param rows the character row of a player with containers of the operation's
     */
    public Market(GameWorld world, Items items, AuctionStore store, Supplier<List<Player>> players, Consumer<Player> save,
            fastrsc.server.Handoff handoff, Rows rows, boolean strict, boolean staffDelete, int maxListings,
            int maxListingsPerItem) {
        this.world = world;
        this.items = items;
        this.store = store;
        this.tables = new AuctionTables(store.loadAuctions().join());
        this.players = players;
        this.save = save;
        this.handoff = handoff;
        this.rows = rows;
        this.strict = strict;
        this.staffDelete = staffDelete;
        this.maxListings = maxListings;
        this.maxListingsPerItem = maxListingsPerItem;
    }

    /** Whether no task is queued and no operation is in flight. */
    public boolean idle() {
        return auctionTasks.isEmpty() && departures.isEmpty() && refreshRequests.isEmpty() && inFlight.isEmpty();
    }

    /** {@code getAuctionItems}: the cached listings, in the order they were read. */
    public List<Listing> auctionItems() {
        return auctionItems;
    }

    // ---- what packets and plugins queue (Market.java:46-73) ----

    public void addBuyAuctionItemTask(Player p, int auctionId, int amount) {
        auctionTasks.add(new Task(p, () -> buy(p, auctionId, amount, false)));
    }

    public void addCancelAuctionItemTask(Player p, int auctionId) {
        auctionTasks.add(new Task(p, () -> cancel(p, auctionId, false)));
    }

    /** The listing's time is taken now, as the task is queued (reference Market.java:58-61). */
    public void addNewAuctionItemTask(Player p, int itemId, int amount, int price) {
        Listing l = new Listing(-1, itemId, amount, amount, price, (int) p.databaseId, p.username, "", world.wallTime() / 1000);
        auctionTasks.add(new Task(p, () -> newAuction(p, l)));
    }

    /**
     * {@code ActionSender.sendOpenAuctionHouse} (ActionSender.java:2295-2297) queues this. A player already waiting for
     * one in this pass gets the one, a deliberate deviation (design §2, D-auction-bounds).
     */
    public void addRequestOpenAuctionHouseTask(Player p) {
        if (!refreshRequests.contains(p)) {
            refreshRequests.add(p);
        }
    }

    /** At login, off the wilderness (ActionSender.java:2153-2157). */
    public void addCollectableItemsNotificationTask(Player p) {
        auctionTasks.add(new Task(p, () -> collectibleNotification(p)));
    }

    /** A banker's or Gundai's collection (Bank.java:724-726). */
    public void addPlayerCollectItemsTask(Player p) {
        auctionTasks.add(new Task(p, () -> collect(p, false)));
    }

    public void addModeratorDeleteItemTask(Player p, int auctionId) {
        auctionTasks.add(new Task(p, () -> moderatorDelete(p, auctionId)));
    }

    // ---- the pass (reference Market.java:143-152) ----

    /**
     * One pass: the expiry check once a game minute, the lost answers asked after, every task queued (a player's behind
     * its operation not yet settled), the cache reloaded when the active count moved, then the open requests, which the
     * tasks may have queued.
     */
    public void process() {
        if (world.gameTime() - lastCleanUp > 60000) {
            checkAndRemoveExpiredItems();
        }
        settleLost();
        List<Task> waited = new ArrayList<>(departures);
        departures.clear();
        for (Task t : waited) {
            then(t.player(), t.work());
        }
        Task task;
        while ((task = auctionTasks.poll()) != null) {
            then(task.player(), task.work());
        }
        if (reloadWanted && !reloading) {
            reload();
        }
        if (tables.auctionCount() != auctionItems.size()) {
            auctionItems = tables.auctionItems();
        }
        Player p;
        while ((p = refreshRequests.poll()) != null) {
            Player owner = p;
            guarded(() -> open(owner));
        }
    }

    /** A failing task is logged and the next one runs (Market.java:113-129); a {@link Mismatch} stops the pass. */
    private void guarded(Runnable task) {
        try {
            task.run();
        } catch (Mismatch e) {
            throw e;
        } catch (RuntimeException e) {
            if (e instanceof UnsupportedOperationException u) {
                world.notBuilt.contain(u, "the world", "an auction house task");
            }
            world.log("market: " + e);
        }
    }

    // ---- operations: asked, answered, settled ----

    private long nextKey() {
        return ++keys;
    }

    /**
     * {@code task} now, or once no operation of the player's, nor of any player whose saves go with its, is in flight: an
     * operation writes those players' rows too, which must not be written while one of theirs is unsettled.
     */
    private void then(Player p, Runnable task) {
        // A player out of the world takes no task: its final row is taken already, which an operation for it would
        // leave behind, and what it would have collected stays claimed for its next login.
        if (p.removed) {
            return;
        }
        // Its saves go with those of a player whose final save is not yet answered: an operation would store what it took
        // from that player before that player's final row. It waits for the answer.
        if (rows.awaitsDeparture(p)) {
            departures.add(new Task(p, task));
            return;
        }
        Escrow busy = busy(p);
        if (busy != null) {
            busy.waiting.add(() -> then(p, task));
        } else {
            guarded(task);
        }
    }

    /** The operation in flight of the player's, or of a player whose saves go with its; null when none is. */
    private Escrow busy(Player p) {
        if (p.auction != null) {
            return p.auction;
        }
        for (Player m : rows.joined(p)) {
            if (m.auction != null) {
                return m.auction;
            }
        }
        return null;
    }

    /**
     * Asks for {@code e}'s transaction; the player's saves and auction tasks wait until it is settled. Its row was made
     * from the player as it is now: a player has one operation at a time, which is why tasks wait ({@link #then}).
     */
    private void start(Player p, Escrow e) {
        if (p.auction != null) {
            throw new IllegalStateException(p.username + " has an auction operation in flight");
        }
        p.auction = e;
        inFlight.add(p);
        ask(p, e);
    }

    /**
     * The transaction of {@code e}'s rows with its player and the players whose saves go with its, each as it stands with
     * the hand-overs it carries, as a joint save writes them (D-joint-saves): an item handed over in the tick is stored
     * on both sides or neither. Asked once no other of those players has an operation the store has been asked for. One
     * that is itself waiting to be asked has written nothing, so what it holds is in its player's last committed row:
     * that player is written as still holding it, in its bank, and its operation is asked after this one. Waiting only on
     * operations the store has keeps two waiting ones from waiting on each other. The audit log's lines go to its file
     * first, as a save's do.
     */
    private void ask(Player p, Escrow e) {
        for (Player m : rows.joined(p)) {
            if (m != p && m.auction != null && m.auction.asked != null) {
                m.auction.waiting.add(() -> ask(p, e));
                return;
            }
        }
        List<CharacterStore.ToSave> saves = new ArrayList<>();
        e.with.clear();
        e.rides.clear();
        e.written.clear();
        e.cluster = world.audit.number();
        StringBuilder members = new StringBuilder();
        for (Player m : rows.joined(p)) {
            members.append(members.isEmpty() ? "" : ",").append(m.databaseId);
        }
        for (Player m : rows.joined(p)) {
            CharacterStore.ToSave t;
            if (m == p) {
                t = rows.operationRow(p, e.inventory == null ? p.inventory : e.inventory, e.bank == null ? p.bank : e.bank);
            } else if (m.auction != null) {
                List<Item> bank = AuctionRows.copy(m.bank);
                for (Item it : m.auction.held) {
                    var _ = AuctionRows.bankAdd(bank, Integer.MAX_VALUE, it.id, it.amount);
                }
                t = rows.operationRow(m, m.inventory, bank);
            } else {
                t = rows.operationRow(m, m.inventory, m.bank);
            }
            e.with.add(m);
            e.rides.add(t.handovers());
            List<Handover> all = new ArrayList<>(t.handovers());
            if (m == p) {
                all.addAll(e.own);
            }
            // One joint: the players an operation writes are written afterwards only together, should it meet an outage.
            // A hosted bot's seat told of the save, a durable one, which writes none of its memory (docs/hosted-engine.md
            // §10): a deliberate deviation (design §2, D-hosted-engine).
            HostedMemory.Saved hosted = m.hostedMemory == null ? null : m.hostedMemory.take(HostedMemory.DURABLE);
            saves.add(new CharacterStore.ToSave(t.row(), t.release(), t.periodic(), t.group(), all, 1, t.staffEdits(), hosted));
            world.audit.text('T', world.savePass, m.databaseId + "\t" + m.username + "\tauction\t" + e.cluster + "\t" + members + "\t");
        }
        world.audit.flush();
        try {
            AuctionStore.Submitted asked = store.auction(e.op, saves);
            e.asked = asked.answer();
            e.written.addAll(asked.rows());
            for (int i = 0; i < saves.size(); i++) {
                HostedMemory.Saved hosted = saves.get(i).hosted();
                if (hosted != null) {
                    HostedMemory.Source memory = e.with.get(i).hostedMemory;
                    var _ = asked.rows().get(i).thenRun(() -> memory.stored(hosted));
                }
            }
        } catch (RuntimeException x) {
            // The store took nothing: written nothing.
            notWritten(p, e, "not asked: " + x, () -> guarded(e.failed));
            runWaiting(p, e);
            return;
        }
        handoff.then(e.asked, (answer, failure) -> answered(p, e, answer, failure));
    }

    /**
     * The store's answer. Its refusals and the session's loss are told only of a transaction that wrote nothing; any other
     * failure may have come after the commit, so what was paid is held until the store says whether it landed.
     */
    private void answered(Player p, Escrow e, AuctionStore.Answer answer, Throwable failure) {
        if (e.done) {
            return;
        }
        Throwable cause = cause(failure);
        if (cause == null) {
            audited(p, e, "committed", answer.auctions().isEmpty() ? "" : String.valueOf(answer.auctions().getFirst().id()));
            leftOut(e);
            settled(p, e);
            guarded(() -> e.landed.accept(answer));
        } else if (cause instanceof AuctionStore.Refused r) {
            applyRows(r.rows());
            notWritten(p, e, "refused: " + r.why(), () -> e.refused.accept(r));
        } else if (cause instanceof fastrsc.server.persist.SessionLost) {
            // The world no longer holds the player's session: it is stopping, and what the database holds is its.
            audited(p, e, "session-lost", "");
            settled(p, e);
            giveRides(e);
        } else {
            audited(p, e, "unknown", String.valueOf(cause));
            e.hold.run();
            e.unknown = true;
            e.settleAt = world.gameTime();
            world.log((fastrsc.server.persist.Unreachable.is(cause) ? "" : "ALERT ") + "market: the answer to " + p.username
                    + "'s auction operation was lost (" + cause + "); its items are held until the store says whether it landed");
        }
        runWaiting(p, e);
    }

    /**
     * The operation wrote nothing: the hand-overs it carried go back to their players for their next saves; a return to
     * claims keeps its items held and is asked again, anything else is settled and {@code then} runs.
     */
    private void notWritten(Player p, Escrow e, String why, Runnable then) {
        audited(p, e, "refused", why);
        giveRides(e);
        if (e.retries) {
            e.retry = true;
            e.settleAt = world.gameTime() + SETTLE_RETRY_MS;
            world.log("ALERT market: could not put " + p.username + "'s returned items into a claim; they are held and asked again: " + why);
            return;
        }
        settled(p, e);
        guarded(then);
    }

    /** The audit log's answer line for the operation: as a save's, with the operation's key and its detail. */
    private void audited(Player p, Escrow e, String outcome, String detail) {
        world.audit.text('A', world.savePass, p.databaseId + "\t" + p.username + "\t" + outcome + "\t" + e.cluster + "\tauction "
                + e.op.key() + (detail.isEmpty() ? "" : " " + detail));
    }

    /**
     * Each player the landed operation left out, its session lost alone: its answer line, and its side of each hand-over
     * the operation wrote with it flagged, as a joint save's member that could not be saved is (Logins.answered).
     */
    private void leftOut(Escrow e) {
        List<Handover> all = new ArrayList<>(e.own);
        e.rides.forEach(all::addAll);
        for (int i = 1; i < e.with.size() && i < e.written.size(); i++) {
            CompletableFuture<Void> w = e.written.get(i);
            if (!w.isCompletedExceptionally() || !(cause(w.exceptionNow()) instanceof fastrsc.server.persist.SessionLost)) {
                continue;
            }
            Player m = e.with.get(i);
            world.audit.text('A', world.savePass, m.databaseId + "\t" + m.username + "\tsession-lost\t" + e.cluster + "\tauction "
                    + e.op.key());
            for (Handover h : all) {
                if (h.giver() == m.databaseId || h.taker() == m.databaseId) {
                    world.audit.flagged(m, h, e.cluster);
                }
            }
        }
    }

    /** The hand-overs an operation that wrote nothing carried, back at the head of each player's for its next save. */
    private static void giveRides(Escrow e) {
        for (int i = 0; i < e.with.size(); i++) {
            List<Handover> taken = e.rides.get(i);
            if (taken.isEmpty()) {
                continue;
            }
            Player m = e.with.get(i);
            if (m.handovers == null) {
                m.handovers = new ArrayList<>(taken.size());
            }
            m.handovers.addAll(0, taken);
        }
        e.rides.clear();
        e.with.clear();
    }

    /** The operation is over: the player's saves and tasks go on, unless what it does next holds them again. */
    private void settled(Player p, Escrow e) {
        e.done = true;
        if (p.auction == e) {
            p.auction = null;
        }
        inFlight.remove(p);
    }

    /** What waited for {@code e}, once it is settled, each to run or wait again behind what is in flight now. */
    private void runWaiting(Player p, Escrow e) {
        if (!e.done) {
            return;
        }
        while (!e.waiting.isEmpty()) {
            guarded(e.waiting.poll());
        }
    }

    /**
     * Each lost answer asked after once its pause has passed: landed, applied; not, returned. Each return the store
     * failed, asked again.
     */
    private void settleLost() {
        for (Player p : List.copyOf(inFlight)) {
            Escrow e = p.auction;
            if (e != null && e.retry && world.gameTime() >= e.settleAt) {
                retried(p, e);
                continue;
            }
            if (e == null || !e.unknown || e.settling || world.gameTime() < e.settleAt) {
                continue;
            }
            e.settling = true;
            handoff.then(store.auctionLanded(p.databaseId, e.op.key()), (landed, failure) -> {
                e.settling = false;
                if (e.done) {
                    return;
                }
                if (failure == null) {
                    decided(p, e, landed);
                } else if (cause(failure) instanceof fastrsc.server.persist.SessionLost) {
                    // As answered: the session is no longer this world's, nor the character.
                    settled(p, e);
                    runWaiting(p, e);
                } else {
                    e.settleAt = world.gameTime() + SETTLE_RETRY_MS;
                }
            });
        }
    }

    /** A return the store wrote nothing of, asked again: its items into a new one, at once. */
    private void retried(Player p, Escrow e) {
        List<Item> owed = new ArrayList<>(e.held);
        settled(p, e);
        toClaim(p, owed);
        runWaiting(p, e);
    }

    /** What the store said of a lost answer: landed, applied as an answer; not, as a failure. */
    private void decided(Player p, Escrow e, boolean landed) {
        world.log("market: " + p.username + "'s lost auction operation " + (landed ? "landed" : "did not land"));
        audited(p, e, landed ? "committed" : "refused", "settled");
        settled(p, e);
        if (landed) {
            reloadWanted = true;
            guarded(() -> e.landed.accept(AuctionStore.Answer.NONE));
        } else {
            giveRides(e);
            if (e.retries) {
                toClaim(p, new ArrayList<>(e.held));
            } else {
                guarded(e.failed);
            }
        }
        runWaiting(p, e);
    }

    /** The realm's rows read again, each taken over an older one: once a pass at most, after lost answers that landed. */
    private void reload() {
        reloadWanted = false;
        reloading = true;
        handoff.then(store.loadAuctions(), (t, failure) -> {
            reloading = false;
            if (t != null) {
                applyRows(new AuctionStore.Answer(t.auctions(), t.claims()));
            } else {
                reloadWanted = true;
            }
        });
    }

    /**
     * At a stop, before the final saves: each operation in flight is waited for, and what its answer starts (a decision
     * again, a return to claims, a task that waited), until none is or {@code waitMs} has passed. One still unsettled
     * leaves its player, and those whose saves go with its, unsaved: the database keeps them before it or after it.
     */
    public void settleForStop(long waitMs) {
        long until = System.nanoTime() + waitMs * 1_000_000;
        while (!inFlight.isEmpty() && System.nanoTime() < until) {
            boolean moved = false;
            for (Player p : List.copyOf(inFlight)) {
                Escrow e = p.auction;
                if (e == null || e.done) {
                    inFlight.remove(p);
                    moved = true;
                    continue;
                }
                try {
                    moved |= settleAtStop(p, e, until);
                } catch (RuntimeException x) {
                    world.log("ALERT market: settling " + p.username + "'s auction operation at the stop failed: " + x);
                }
            }
            if (!moved) {
                try {
                    Thread.sleep(50);
                } catch (InterruptedException x) {
                    Thread.currentThread().interrupt();
                    break;
                }
            }
        }
        for (Player p : inFlight) {
            world.log("ALERT market: " + p.username + "'s auction operation is not settled at the stop");
        }
    }

    /** One step of settling {@code e} at the stop; whether it moved. */
    private boolean settleAtStop(Player p, Escrow e, long until) {
        if (e.asked == null) {
            // Waits for another's operation to settle.
            return false;
        }
        if (e.retry) {
            retried(p, e);
            return true;
        }
        long left = Math.max(1, until - System.nanoTime());
        if (!e.unknown) {
            try {
                answered(p, e, e.asked.get(left, java.util.concurrent.TimeUnit.NANOSECONDS), null);
            } catch (java.util.concurrent.ExecutionException x) {
                answered(p, e, null, x.getCause());
            } catch (java.util.concurrent.TimeoutException x) {
                return false;
            } catch (InterruptedException x) {
                Thread.currentThread().interrupt();
                return false;
            }
            return true;
        }
        try {
            decided(p, e, store.auctionLanded(p.databaseId, e.op.key()).get(left, java.util.concurrent.TimeUnit.NANOSECONDS));
            return true;
        } catch (java.util.concurrent.ExecutionException x) {
            if (cause(x) instanceof fastrsc.server.persist.SessionLost) {
                settled(p, e);
                runWaiting(p, e);
                return true;
            }
            return false;
        } catch (java.util.concurrent.TimeoutException x) {
            return false;
        } catch (InterruptedException x) {
            Thread.currentThread().interrupt();
            return false;
        }
    }

    /** The players whose auction operations are not settled. */
    public List<Player> unsettled() {
        return List.copyOf(inFlight);
    }

    private static Throwable cause(Throwable t) {
        while (t instanceof java.util.concurrent.CompletionException || t instanceof java.util.concurrent.ExecutionException) {
            if (t.getCause() == null) {
                break;
            }
            t = t.getCause();
        }
        return t;
    }

    // ---- the other worlds' news (docs/auction-house.md §3) ----

    /**
     * Rows into the tables, each taken over an older one, and each cached listing of a row taken updated in place, as
     * this world's own purchase updates it (BuyMarketItemTask.java:110-115); one sold out shows none left until the cache
     * is read again.
     */
    private void applyRows(AuctionStore.Answer rows) {
        for (AuctionStore.Auction a : tables.apply(rows)) {
            for (Listing cached : auctionItems) {
                if (cached.auctionId == a.id()) {
                    cached.amountLeft = a.amountLeft();
                    cached.price = a.price();
                }
            }
        }
    }

    /** Another world's rows, or its sale's lines for a seller here, at the tick boundary. */
    public void received(AuctionNews news) {
        switch (news) {
            case AuctionNews.Rows r -> applyRows(new AuctionStore.Answer(r.auctions(), r.claims()));
            case AuctionNews.Sold s -> {
                Player seller = byDatabaseId(s.seller());
                if (seller != null) {
                    s.lines().forEach(line -> message(seller, line));
                }
            }
        }
    }

    /** {@code checkAndRemoveExpiredItems} (Market.java:75-107). With {@code TIME_LIMIT} at its maximum, nothing expires. */
    private void checkAndRemoveExpiredItems() {
        for (Listing l : List.copyOf(auctionItems)) {
            if (l.hasExpired(world.wallTime())) {
                // The claim is what is left, a deliberate deviation (design §2, U168).
                AuctionStore.Op op = new AuctionStore.Remove(nextKey(), l.auctionId, "Expired", world.wallTime() / 1000);
                handoff.then(store.auction(op, List.of()).answer(), (answer, failure) -> {
                    if (answer == null) {
                        if (cause(failure) instanceof AuctionStore.Refused r) {
                            applyRows(r.rows());
                        }
                        return;
                    }
                    applyRows(answer);
                    Player seller = byDatabaseId(l.seller);
                    if (seller != null) {
                        message(seller, "@gre@[Auction House] @whi@Your auction - @lre@" + def(l.catalogId).name() + " x" + l.amountLeft
                                + "@whi@ has expired!");
                        message(seller, "You can collect it back from a banker.");
                    }
                });
            }
        }
        lastCleanUp = world.gameTime();
    }

    // ---- the tasks ----

    /**
     * Whether the player is in a trade or a duel, in which an auction house action is refused,
     * a deliberate deviation (design §2, U170).
     */
    public static boolean trading(Player p) {
        return p.trade.active || p.duel.active;
    }

    /**
     * Whether the inventory can take the item: within the world's {@code restrict_item_id} and the client's highest item.
     * Upstream's add refuses the one and drops the other to the ground (Inventory.java:103-121).
     */
    private boolean holds(Player p, int id) {
        int restrict = world.config.game().restrictItemId();
        return (restrict < 0 || id <= restrict) && id <= p.profile.maxItemId();
    }

    /**
     * {@code BuyMarketItemTask.doTask} (BuyMarketItemTask.java:29-130); {@code again} when the store refused it as decided
     * on rows another world has since changed.
     */
    private void buy(Player buyer, int auctionId, int asked, boolean again) {
        if (trading(buyer)) {
            return;
        }
        Listing item = tables.auctionItem(auctionId);
        if (item == null || item.amountLeft <= 0) {
            box(buyer, "@red@[Auction House - Error] % @whi@ This item is sold out! % Click 'Refresh' to update the Auction.");
            return;
        }
        int amount = asked;
        if (amount <= 0) {
            box(buyer, "@red@[Auction House - Error] % @whi@ Invalid amount");
            return;
        }
        if (item.seller == buyer.databaseId) {
            box(buyer, "@red@[Auction House - Error] % @whi@ You can't buy your own object, please select another item. % Or cancel this item from the 'My Auction' tab.");
            return;
        }
        if (amount > item.amountLeft) {
            amount = item.amountLeft;
        }
        int auctionPrice = AuctionStore.share(item.price, amount, item.amountLeft);
        if (countCoins(buyer) < auctionPrice) {
            box(buyer, "@ora@[Auction House - Warning] % @whi@ You don't have enough coins!");
            return;
        }
        if (!online(buyer)) {
            return;
        }
        ItemDef def = def(item.catalogId);
        // Only an unstackable item can go to the inventory, a note of it when more than one (BuyMarketItemTask.java:65-70).
        // One the inventory cannot take goes to the bank, a deliberate deviation (design §2, U171).
        boolean toInventory = buyer.inventory.size() < MAX_INVENTORY && !def.isStackable() && buyer.inventory.size() + amount <= MAX_INVENTORY
                && holds(buyer, item.catalogId);
        if (!toInventory && buyer.bank.size() >= items.maxBankSize()) {
            box(buyer, "@red@[Auction House - Error] % @whi@ Unable to buy auction, no space left in your inventory or bank.");
            return;
        }
        boolean noted = toInventory && amount > 1;
        char planned = toInventory ? fastrsc.server.audit.AuditLog.INVENTORY : fastrsc.server.audit.AuditLog.BANK;
        List<Item> inventory = AuctionRows.copy(buyer.inventory);
        List<Item> bank = AuctionRows.copy(buyer.bank);
        if (toInventory) {
            AuctionRows.inventoryAdd(inventory, def.isStackable(), item.catalogId, amount, noted);
        } else {
            // The rows' copies: the room and the coins were checked above.
            var _ = AuctionRows.bankAdd(bank, items.maxBankSize(), item.catalogId, amount);
        }
        var _ = AuctionRows.removeStackable(inventory, COINS, auctionPrice);
        int n = amount;
        Escrow e = new Escrow(new AuctionStore.Buy(nextKey(), auctionId, (int) buyer.databaseId, buyer.username, n, auctionPrice,
                world.wallTime() / 1000, def.name()), inventory, bank);
        boolean[] paid = {false};
        e.hold = () -> {
            if (!paid[0]) {
                paid[0] = holdStackable(buyer, e, COINS, auctionPrice);
            }
        };
        e.landed = answer -> {
            applyRows(answer);
            // What is left, and the price less what was paid (AuctionStore.share).
            item.amountLeft = item.amountLeft - n;
            item.price = item.price - auctionPrice;
            for (AuctionStore.Auction a : answer.auctions()) {
                item.amountLeft = a.amountLeft();
                item.price = a.price();
            }
            char to;
            if (inline(e)) {
                // In the pass that asked, the coins never taken aside: upstream's order, the item, then the coins
                // (BuyMarketItemTask.java:65-77).
                if (toInventory) {
                    // As the rows planned above; check() says if the containers came out otherwise.
                    var _ = items.inventoryAdd(buyer, item.catalogId, noted ? n : 1, noted, true);
                } else {
                    var _ = items.bankAdd(buyer, item.catalogId, n, false);
                }
                var _ = items.carriedRemove(buyer, COINS, auctionPrice, false, true);
                check(buyer, inventory, bank);
                to = planned;
            } else {
                // The coins are paid (none held at a price of nothing): what the escrow held goes nowhere.
                e.held.clear();
                e.slots.clear();
                List<Item> owed = new ArrayList<>();
                to = deliver(buyer, item.catalogId, n, noted, toInventory, owed);
                toClaim(buyer, owed);
            }
            if (to == fastrsc.server.audit.AuditLog.INVENTORY) {
                box(buyer, "@gre@[Auction House - Success] % @whi@ The item has been added to your inventory.");
            } else if (to == fastrsc.server.audit.AuditLog.BANK) {
                box(buyer, "@gre@[Auction House - Success] % @whi@ The item has been added to your bank.");
            }
            save.accept(buyer);
            Player seller = byDatabaseId(item.seller);
            if (seller != null) {
                message(seller, "@gre@[Auction House]@lre@ " + n + "x " + def.name() + "@whi@ has been sold!");
                message(seller, "@gre@[Auction House]@whi@ You can collect your earnings from a bank.");
                save.accept(seller);
            }
            for (Listing cached : auctionItems) {
                if (cached.auctionId == item.auctionId) {
                    cached.amountLeft = item.amountLeft;
                    cached.price = item.price;
                }
            }
            addRequestOpenAuctionHouseTask(buyer);
        };
        e.refused = r -> {
            giveBack(buyer, e);
            if (r.why() == AuctionStore.Refused.Why.CHANGED && !again) {
                // Another world's purchase came first: decided again on the rows as they are.
                then(buyer, () -> buy(buyer, auctionId, asked, true));
            } else {
                box(buyer, "@red@[Auction House - Error] % @whi@ This item is sold out! % Click 'Refresh' to update the Auction.");
            }
        };
        e.failed = () -> {
            giveBack(buyer, e);
            box(buyer, DATABASE);
        };
        // Live, the coins are taken aside as it is asked, so nothing else can spend them; where the game thread waits,
        // the answer comes in this pass and they are taken as upstream takes them.
        if (!handoff.waits()) {
            e.hold.run();
            if (!paid[0] && auctionPrice > 0) {
                return;
            }
        }
        // The purchase's hand-over rides on the buyer's row in its transaction, stored exactly when the item is
        // (D-handover-rows); its lines are in the audit log's file before it.
        e.own.add(new Handover(world.savePass, item.auctionId, item.seller, buyer.databaseId, item.catalogId, noted, n,
                fastrsc.server.audit.AuditLog.AUCTION, System.currentTimeMillis()));
        world.audit.side(buyer, planned, item.catalogId, noted, n, fastrsc.server.audit.AuditLog.AUCTION, item.auctionId);
        world.audit.side(buyer, fastrsc.server.audit.AuditLog.INVENTORY, COINS, false, -(long) auctionPrice,
                fastrsc.server.audit.AuditLog.AUCTION_PAY, item.auctionId);
        start(buyer, e);
    }

    /** {@code CancelMarketItemTask.doTask} (CancelMarketItemTask.java:27-74); {@code again} as a purchase's. */
    private void cancel(Player owner, int auctionId, boolean again) {
        if (trading(owner)) {
            return;
        }
        Listing item = tables.auctionItem(auctionId);
        if (item == null) {
            addRequestOpenAuctionHouseTask(owner);
            return;
        }
        int itemIndex = item.catalogId;
        int amount = item.amountLeft;
        if (!online(owner)) {
            return;
        }
        if (owner.databaseId != item.seller && !owner.isAdmin()) {
            world.log("Auction Player Database ID Mismatch, possible auction cancel packet manipulation by " + owner.username);
            return;
        }
        if (owner.databaseId != item.seller) {
            // An admin's cancel of another's listing is a moderator's delete: the items to the seller's claims, behind
            // staff_auction_delete, a deliberate deviation (design §2, D-auction-staff-cancel).
            moderatorDelete(owner, auctionId);
            return;
        }
        ItemDef def = def(itemIndex);
        // As a purchase's (U171).
        boolean toInventory = owner.inventory.size() < MAX_INVENTORY && !def.isStackable() && owner.inventory.size() + amount <= MAX_INVENTORY
                && holds(owner, itemIndex);
        if (!toInventory && owner.bank.size() >= items.maxBankSize()) {
            box(owner, "@red@[Auction House - Error] % @whi@ Unable to cancel auction! % % @red@Reason: @whi@No space left in your bank or inventory.");
            save.accept(owner);
            addRequestOpenAuctionHouseTask(owner);
            return;
        }
        boolean noted = toInventory && amount > 1;
        char planned = toInventory ? fastrsc.server.audit.AuditLog.INVENTORY : fastrsc.server.audit.AuditLog.BANK;
        List<Item> inventory = AuctionRows.copy(owner.inventory);
        List<Item> bank = AuctionRows.copy(owner.bank);
        if (toInventory) {
            AuctionRows.inventoryAdd(inventory, def.isStackable(), itemIndex, amount, noted);
        } else {
            var _ = AuctionRows.bankAdd(bank, items.maxBankSize(), itemIndex, amount);
        }
        Escrow e = new Escrow(new AuctionStore.Cancel(nextKey(), auctionId, amount), inventory, bank);
        e.landed = answer -> {
            applyRows(answer);
            char to;
            if (inline(e)) {
                if (toInventory) {
                    // As the rows planned above; check() says if the containers came out otherwise.
                    var _ = items.inventoryAdd(owner, itemIndex, noted ? amount : 1, noted, true);
                } else {
                    var _ = items.bankAdd(owner, itemIndex, amount, false);
                }
                check(owner, inventory, bank);
                to = planned;
            } else {
                List<Item> owed = new ArrayList<>();
                to = deliver(owner, itemIndex, amount, noted, toInventory, owed);
                toClaim(owner, owed);
            }
            if (to == fastrsc.server.audit.AuditLog.INVENTORY) {
                box(owner, "@gre@[Auction House - Success] % @whi@ The item has been canceled and returned to your inventory.");
            } else if (to == fastrsc.server.audit.AuditLog.BANK) {
                box(owner, "@gre@[Auction House - Success] % @whi@ The item has been canceled and returned to your bank. % Talk with a Banker to collect your item(s).");
            }
            save.accept(owner);
            addRequestOpenAuctionHouseTask(owner);
        };
        e.refused = r -> {
            if (r.why() == AuctionStore.Refused.Why.CHANGED && !again) {
                then(owner, () -> cancel(owner, auctionId, true));
            } else {
                addRequestOpenAuctionHouseTask(owner);
            }
        };
        e.failed = () -> box(owner, DATABASE);
        world.audit.side(owner, planned, itemIndex, noted, amount, fastrsc.server.audit.AuditLog.AUCTION_CANCEL, item.auctionId);
        start(owner, e);
    }

    /** {@code NewMarketItemTask.doTask} (NewMarketItemTask.java:35-131). */
    private void newAuction(Player owner, Listing newItem) {
        if (trading(owner)) {
            return;
        }
        ItemDef def = def(newItem.catalogId);
        if (newItem.catalogId == COINS || def.isUntradable()) {
            box(owner, "@red@[Auction House - Error] % @whi@ You cannot sell that item on auction house!");
            return;
        }
        if (newItem.price < 1) {
            box(owner, "@red@[Auction House - Error] % @whi@ Price must be greater than zero");
            return;
        }
        if (newItem.amount < 1) {
            box(owner, "@red@[Auction House - Error] % @whi@ Amount must be greater than zero");
            return;
        }
        if (countAny(owner, newItem.catalogId) < newItem.amount) {
            return;
        }
        // With auction_max_listings set, a seller's listings at once are bounded,
        // a deliberate deviation (design §2, D-auction-bounds).
        if (maxListings > 0 && tables.listedBy((int) owner.databaseId) >= maxListings) {
            box(owner, "@red@[Auction House - Error] % @whi@ You can have at most " + maxListings + " items listed at once.");
            return;
        }
        // A listing is of the item id, whichever form, noted or not, was sold.
        if (maxListingsPerItem > 0 && tables.listedBy((int) owner.databaseId, newItem.catalogId) >= maxListingsPerItem) {
            box(owner, "@red@[Auction House - Error] % @whi@ You can have at most " + maxListingsPerItem
                    + " listings of that item at once.");
            return;
        }
        if (!online(owner)) {
            return;
        }
        // The inventory's items of the id, noted or not, in order, until the amount is met; the last may be
        // part of a stack (NewMarketItemTask.java:83-103). The sum is a long, a deliberate deviation (design §2, U172).
        List<Item> toAuction = new ArrayList<>();
        List<Integer> amounts = new ArrayList<>();
        long total = 0;
        for (Item x : owner.inventory) {
            if (x.id != newItem.catalogId) {
                continue;
            }
            if (x.amount + total == newItem.amount) {
                total += x.amount;
                toAuction.add(x);
                amounts.add(x.amount);
                break;
            } else if (x.amount + total > newItem.amount) {
                int partial = (int) (newItem.amount - total);
                total += partial;
                toAuction.add(x);
                amounts.add(partial);
                break;
            } else {
                total += x.amount;
                toAuction.add(x);
                amounts.add(x.amount);
            }
        }
        if (toAuction.isEmpty()) {
            return;
        }
        // Upstream takes them before the listing's row is written and puts them back if it is not (:108-129): here they are
        // held until the transaction answers.
        List<Item> held = new ArrayList<>();
        List<Integer> slots = new ArrayList<>();
        for (int i = 0; i < toAuction.size(); i++) {
            Item x = toAuction.get(i);
            slots.add(owner.inventory.indexOf(x));
            held.add(new Item(x.id, amounts.get(i), x.noted, false));
            items.removeInventoryItem(owner, x, amounts.get(i));
        }
        Escrow e = new Escrow(new AuctionStore.Sell(nextKey(), newItem.catalogId, newItem.amount, newItem.price, newItem.seller,
                newItem.sellerName, newItem.time), null, null);
        e.held.addAll(held);
        e.slots.addAll(slots);
        e.landed = answer -> {
            applyRows(answer);
            e.held.clear();
            e.slots.clear();
            box(owner, "@gre@[Auction House - Success] % @whi@ Auction has been listed % " + newItem.amount + "x @yel@" + def.name()
                    + " @whi@for @yel@" + newItem.price + "gp");
            save.accept(owner);
            addRequestOpenAuctionHouseTask(owner);
        };
        // Each item back as it was taken, a deliberate deviation (design §2, U169).
        e.failed = () -> {
            giveBack(owner, e);
            box(owner, "@red@[Auction House - Error] % @whi@ Failed to add item to Auction. % Item(s) have been returned to your inventory.");
            save.accept(owner);
            addRequestOpenAuctionHouseTask(owner);
        };
        e.refused = r -> e.failed.run();
        // The listing's id is the store's: its answer line in the audit log names it.
        for (Item x : held) {
            world.audit.side(owner, fastrsc.server.audit.AuditLog.INVENTORY, x.id, x.noted, -(long) x.amount, fastrsc.server.audit.AuditLog.AUCTION, 0);
        }
        start(owner, e);
    }

    /** {@code CollectibleItemsNotificationTask.doTask} (CollectibleItemsNotificationTask.java:23-40). */
    private void collectibleNotification(Player p) {
        List<AuctionStore.Claim> list = tables.collectibleItems((int) p.databaseId);
        StringBuilder text = new StringBuilder("Following items have been removed from market: % ");
        for (AuctionStore.Claim c : list) {
            text.append(" @lre@").append(def(c.itemId()).name()).append(" @whi@x @cya@").append(c.amount()).append(" ")
                    .append(c.explanation()).append("@whi@ %");
        }
        text.append("@gre@You can claim them back from Auctioneer");
        if (list.isEmpty()) {
            return;
        }
        p.send(new Outbound.Box(true, text.toString()));
    }

    /**
     * {@code PlayerCollectItemsTask.doTask} (PlayerCollectItemsTask.java:27-58). The bank is saved with the claims marked
     * claimed, a deliberate deviation (design §2, D-auction-operations).
     */
    private void collect(Player p, boolean again) {
        List<AuctionStore.Claim> list = tables.collectibleItems((int) p.databaseId);
        if (list.isEmpty()) {
            message(p, "You have no items to collect.");
            return;
        }
        StringBuilder text = new StringBuilder("The following items have been sent to your bank: % ");
        List<AuctionStore.Claim> claimed = new ArrayList<>();
        List<Item> bank = AuctionRows.copy(p.bank);
        for (AuctionStore.Claim c : list) {
            if (bankRequiredSlots(bank, c.itemId(), c.amount()) > items.maxBankSize() - bank.size()) {
                text.append("@gre@Some items are still being held by the auctioneer.% Make more space in your bank to claim them.");
                break;
            }
            var _ = AuctionRows.bankAdd(bank, items.maxBankSize(), c.itemId(), c.amount());
            text.append(" @lre@").append(def(c.itemId()).name()).append(" @whi@x @cya@").append(c.amount()).append("@whi@ ")
                    .append(c.explanation()).append(" %");
            claimed.add(c);
        }
        if (claimed.isEmpty()) {
            p.send(new Outbound.Box(true, text.toString()));
            return;
        }
        List<Integer> ids = new ArrayList<>();
        for (AuctionStore.Claim c : claimed) {
            ids.add(c.id());
        }
        List<Item> inventory = AuctionRows.copy(p.inventory);
        Escrow e = new Escrow(new AuctionStore.Collect(nextKey(), (int) p.databaseId, ids, world.wallTime()), inventory, bank);
        e.landed = answer -> {
            applyRows(answer);
            boolean inline = inline(e);
            List<Item> owed = new ArrayList<>();
            for (AuctionStore.Claim c : claimed) {
                if (inline) {
                    // As the rows planned above; check() says if the bank came out otherwise.
                    var _ = items.bankAdd(p, c.itemId(), c.amount(), false);
                } else {
                    deliver(p, c.itemId(), c.amount(), false, false, owed);
                }
            }
            if (inline) {
                check(p, inventory, bank);
            }
            toClaim(p, owed);
            p.send(new Outbound.Box(true, text.toString()));
            save.accept(p);
        };
        e.refused = r -> {
            if (!again) {
                then(p, () -> collect(p, true));
            }
        };
        e.failed = () -> {};
        for (AuctionStore.Claim c : claimed) {
            world.audit.side(p, fastrsc.server.audit.AuditLog.BANK, c.itemId(), false, c.amount(), fastrsc.server.audit.AuditLog.AUCTION_COLLECT, c.id());
        }
        start(p, e);
    }

    /** How a staff member's removal of a listing ended. */
    public enum Removal {
        /** Sold out, what was left a claim of its seller's. */
        REMOVED,
        /** Not a moderator's, or {@code staff_auction_delete} is off: nothing asked. */
        NOT_STAFF,
        /** The listing is not in this world's tables: nothing asked. */
        UNKNOWN,
        /** The store found it gone or sold out, or, for the website's, its request already answered. */
        GONE,
        /** For the website's: the listing changed since its page read it. */
        CHANGED,
        /** The store's answer was lost: it may or may not have landed. */
        FAILED
    }

    /** {@code ModeratorDeleteAuctionTask.doTask} (ModeratorDeleteAuctionTask.java:26-56). */
    private void moderatorDelete(Player p, int auctionId) {
        staffRemove(p.isMod(), staffName(p.groupId, p.username), auctionId, -1, null, (how, item) -> {
            switch (how) {
                case NOT_STAFF -> {
                    world.log("player " + p.username + " suspicious for tried mod delete auction when not mod");
                    box(p, "@red@[Auction House - Error] % @whi@ Unable to remove auction");
                }
                case UNKNOWN, GONE, CHANGED -> addRequestOpenAuctionHouseTask(p);
                case REMOVED -> {
                    box(p, "@gre@[Auction House - Success] % @whi@ Item has been removed from Auctions. % % Returned to collections for:  "
                            + item.sellerName);
                    addRequestOpenAuctionHouseTask(p);
                }
                case FAILED -> {
                    box(p, "@red@[Auction House - Error] % @whi@ Unable to remove auction");
                    addRequestOpenAuctionHouseTask(p);
                }
            }
        });
    }

    /**
     * The website's delete of a listing (docs/staff-pages.md, Auction house), made as the in-game "[Staff] Delete Item"
     * is, as the staff member who asked: {@code group} their group, {@code version} the listing's as their page read it.
     * The store marks the request made in the removal's own transaction, so a request delivered again removes nothing
     * more; one not made is answered refused with the line the game would show, unless the answer was lost, which leaves
     * the request open for the website to ask again.
     */
    public void staffDelete(String request, int group, String issuer, int auctionId, int version) {
        staffRemove(Player.isMod(group), staffName(group, issuer), auctionId, version, request, (how, item) -> {
            String refused = switch (how) {
                case REMOVED, FAILED -> null;
                case NOT_STAFF -> {
                    world.log("staff " + issuer + " suspicious for tried mod delete auction when not mod");
                    yield "Unable to remove auction";
                }
                case UNKNOWN, GONE -> "This item is sold out!";
                case CHANGED -> "The listing has changed";
            };
            if (refused != null) {
                var _ = store.staffRefused(request, refused);
            }
        });
    }

    /**
     * A staff member's removal: refused unless {@code mod} and {@code staff_auction_delete} is on, nothing asked for a
     * listing this world does not hold, else the store's {@link AuctionStore.Remove}, its rows applied whatever the answer
     * read. {@code done} is told how it ended, with the listing as this world held it.
     */
    private void staffRemove(boolean mod, String staffName, int auctionId, int version, String request,
            java.util.function.BiConsumer<Removal, Listing> done) {
        // staff_auction_delete off answers a moderator as a player, a deliberate deviation (design §2, D-staff-commands):
        // upstream's moderator always deletes.
        if (!mod || !staffDelete) {
            done.accept(Removal.NOT_STAFF, null);
            return;
        }
        Listing item = tables.auctionItem(auctionId);
        // The website's request goes to the store whatever the tables hold: they may not have the listing yet, and the store
        // refuses one sold out.
        if (item == null && request == null) {
            done.accept(Removal.UNKNOWN, null);
            return;
        }
        AuctionStore.Op op = new AuctionStore.Remove(nextKey(), auctionId, "Removed by " + staffName, world.wallTime() / 1000, version,
                request);
        handoff.then(store.auction(op, List.of()).answer(), (answer, failure) -> {
            if (answer != null) {
                applyRows(answer);
                done.accept(Removal.REMOVED, item);
            } else if (cause(failure) instanceof AuctionStore.Refused r) {
                applyRows(r.rows());
                done.accept(r.why() == AuctionStore.Refused.Why.CHANGED ? Removal.CHANGED : Removal.GONE, item);
            } else {
                done.accept(Removal.FAILED, item);
            }
        });
    }

    /**
     * {@code OpenMarketTask.doTask} (OpenMarketTask.java:19-42): a clear (132, 0), then the cache in chunks of
     * 200 (132, 1), at least one; each listing marked the viewer's own, else named by its seller.
     */
    private void open(Player owner) {
        owner.send(new Outbound.AuctionClear());
        List<Listing> snapshot = new ArrayList<>(auctionItems);
        List<Outbound.AuctionListing> chunk = new ArrayList<>();
        for (Listing l : snapshot) {
            if (chunk.size() >= CHUNK) {
                owner.send(new Outbound.AuctionChunk(List.copyOf(chunk)));
                chunk.clear();
            }
            boolean mine = l.seller == owner.databaseId;
            chunk.add(new Outbound.AuctionListing(l.auctionId, l.catalogId, l.amountLeft, l.price, mine, mine ? null : l.sellerName,
                    l.hoursLeft(world.wallTime())));
        }
        owner.send(new Outbound.AuctionChunk(List.copyOf(chunk)));
    }

    // ---- what is held, and what arrives ----

    /**
     * {@code amount} of the stackable {@code id} out of the inventory into the escrow, as a purchase takes it; whether it
     * was taken. None is nothing to take.
     */
    @CheckResult
    private boolean holdStackable(Player p, Escrow e, int id, int amount) {
        if (amount <= 0) {
            return false;
        }
        int slot = -1;
        for (int i = p.inventory.size() - 1; i >= 0; i--) {
            Item it = p.inventory.get(i);
            if (it.id == id && !it.noted) {
                slot = i;
                break;
            }
        }
        if (!items.carriedRemove(p, id, amount, false, true)) {
            return false;
        }
        e.held.add(new Item(id, amount, false, false));
        e.slots.add(slot);
        return true;
    }

    /**
     * Whether {@code e}'s answer came in the pass that asked for it, the player as its row was made: where the game
     * thread waits for the store, unless the answer was lost and settled later.
     */
    private boolean inline(Escrow e) {
        return handoff.waits() && !e.unknown;
    }

    /**
     * What the escrow held, back to the player: onto a stack of it, else to its slot while the inventory has room, else
     * to the bank, else into a claim at the auctioneer; never the ground.
     */
    private void giveBack(Player p, Escrow e) {
        List<Item> unplaced = new ArrayList<>();
        for (int i = e.held.size() - 1; i >= 0; i--) {
            Item it = e.held.get(i);
            if (!put(p, it, e.slots.get(i))) {
                unplaced.add(it);
            }
        }
        e.held.clear();
        e.slots.clear();
        if (!unplaced.isEmpty()) {
            toClaim(p, unplaced);
        }
    }

    /**
     * {@code item} into the inventory, onto a stack of it or its slot where free, else the bank; whether it found room.
     * The inventory only where it can take the item ({@link #holds}).
     */
    @CheckResult
    private boolean put(Player p, Item item, int slot) {
        int need = items.requiredInventorySlots(p, item.id, item.amount, item.noted);
        if (need == 0 && holds(p, item.id)) {
            var _ = items.inventoryAdd(p, item.id, item.amount, item.noted, true);
            return true;
        }
        if (need == 1 && p.inventory.size() < MAX_INVENTORY && holds(p, item.id)) {
            items.inventoryPut(p, slot < 0 ? p.inventory.size() : Math.min(slot, p.inventory.size()),
                    new Item(item.id, item.amount, item.noted, false));
            return true;
        }
        if (bankRequiredSlots(p.bank, item.id, item.amount) <= items.maxBankSize() - p.bank.size()) {
            var _ = items.bankAdd(p, item.id, item.amount, true);
            return true;
        }
        return false;
    }

    /**
     * What an answer brings to a player whose containers may have changed since it was asked: where its transaction put
     * it when it still fits there, else the inventory or the bank, an unstackable's several as a note in the inventory,
     * the inventory only where it can take the item ({@link #holds}); where neither has room, into {@code owed}, for a
     * claim at the auctioneer. Where it went, 0 for owed.
     */
    private char deliver(Player p, int id, int amount, boolean noted, boolean toInventory, List<Item> owed) {
        ItemDef d = def(id);
        boolean asNote = noted || !d.isStackable() && amount > 1;
        boolean inventoryFits = p.inventory.size() + items.requiredInventorySlots(p, id, amount, asNote) <= MAX_INVENTORY && holds(p, id);
        boolean bankFits = bankRequiredSlots(p.bank, id, amount) <= items.maxBankSize() - p.bank.size();
        if (inventoryFits && (toInventory || !bankFits)) {
            var _ = items.inventoryAdd(p, id, amount, asNote, true);
            return fastrsc.server.audit.AuditLog.INVENTORY;
        }
        if (bankFits) {
            var _ = items.bankAdd(p, id, amount, true);
            return fastrsc.server.audit.AuditLog.BANK;
        }
        owed.add(new Item(id, amount, false, false));
        return 0;
    }

    /**
     * Items the player is owed and has no room for, into claims at the auctioneer: the claims and the player without them
     * in one transaction, the items held until it commits, and asked again while the store fails it.
     */
    private void toClaim(Player p, List<Item> owed) {
        if (owed.isEmpty()) {
            return;
        }
        if (p.auction != null) {
            // Not reached: an answer's items are placed once its operation is settled. Its row is made when it runs.
            world.log("ALERT market: " + p.username + "'s returned items wait for an operation in flight");
            p.auction.waiting.add(() -> toClaim(p, owed));
            return;
        }
        List<Integer> ids = new ArrayList<>();
        List<Integer> amounts = new ArrayList<>();
        for (Item it : owed) {
            ids.add(it.id);
            amounts.add(it.amount);
        }
        Escrow e = new Escrow(new AuctionStore.Return(nextKey(), (int) p.databaseId, ids, amounts, world.wallTime() / 1000, "Returned"),
                null, null);
        for (Item it : owed) {
            e.held.add(it);
            e.slots.add(-1);
        }
        e.retries = true;
        e.landed = answer -> {
            applyRows(answer);
            e.held.clear();
            e.slots.clear();
            box(p, "@gre@[Auction House] % @whi@ You have no room for some of your items. % The auctioneer holds them for you to collect.");
        };
        start(p, e);
    }

    /** Where the game thread waits for the store, the engine's containers must be the operation's copies of them. */
    private void check(Player p, List<Item> inventory, List<Item> bank) {
        if (AuctionRows.same(p.inventory, inventory) && AuctionRows.same(p.bank, bank)) {
            return;
        }
        String why = "ALERT market: " + p.username + "'s containers after an auction operation are not the ones its transaction wrote";
        world.log(why);
        if (strict) {
            throw new Mismatch(why);
        }
    }

    // ---- helpers ----

    /** {@code Group.getStaffPrefix} then the name (Player.java:1489-1491, Group.java:52-104). */
    private String staffName(int group, String name) {
        String colour = "";
        if (world.config.custom().wantCustomRankDisplay()) {
            colour = switch (group) {
                case 0 -> "@dcy@";
                case 1 -> "@gre@";
                case 2 -> "@blu@";
                case 3 -> "@bl1@";
                case 5 -> "@red@";
                case 7 -> "@eve@";
                default -> "";
            };
        }
        return colour + name;
    }

    /** {@code World.getPlayer(usernameHash) != null}: still in the world list. */
    private boolean online(Player p) {
        for (Player o : players.get()) {
            if (o.usernameHash == p.usernameHash) {
                return true;
            }
        }
        return false;
    }

    /** {@code World.getPlayerID} (World.java:290-297): the first player in the world list with that database id. */
    private Player byDatabaseId(int id) {
        for (Player o : players.get()) {
            if (o.databaseId == id) {
                return o;
            }
        }
        return null;
    }

    /** {@code Inventory.countId(COINS)}: the unnoted coins (Inventory.java:589-591). */
    private static int countCoins(Player p) {
        return countId(p, COINS, true, false);
    }

    /** {@code Inventory.countId(id, Optional.empty())}: noted or not. */
    private static int countAny(Player p, int id) {
        return countId(p, id, false, false);
    }

    /** {@code Inventory.countId(id, noted)} (Inventory.java:593-606), capped at {@code Integer.MAX_VALUE}. */
    private static int countId(Player p, int id, boolean byNoted, boolean noted) {
        int total = 0;
        for (Item i : p.inventory) {
            if (i.id == id && (!byNoted || i.noted == noted)) {
                if (i.amount > Integer.MAX_VALUE - total) {
                    return Integer.MAX_VALUE;
                }
                total += i.amount;
            }
        }
        return total;
    }

    /** {@code Bank.getRequiredSlots} (Bank.java:269-289): none when a stack of the id has room for the amount. */
    private static int bankRequiredSlots(List<Item> bank, int id, int amount) {
        for (Item b : bank) {
            if (b.id != id || b.amount == Integer.MAX_VALUE) {
                continue;
            }
            return Integer.MAX_VALUE - b.amount < amount ? 1 : 0;
        }
        return 1;
    }

    private ItemDef def(int id) {
        return items.def(id);
    }

    private static void box(Player p, String text) {
        p.send(new Outbound.Box(false, text));
    }

    private static void message(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 0, text));
    }
}
