package fastrsc.server.player;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;

/**
 * A plugin's run of repetitions and its progress bar: upstream's {@code Batch} (plugins/Batch.java), which
 * content's {@code startbatch} makes, sets on the player and its script, and moves with
 * {@code updatebatch}. The bar shows only with {@code batch_progression} and more than one repetition.
 */
public final class Batch {

    private final GameWorld world;
    private final Player player;
    private int current;
    private int totalBatch;
    private int delay;
    private boolean showingBar;
    private boolean completed;
    private int locationX;
    private int locationY;

    public Batch(GameWorld world, Player player) {
        this.world = world;
        this.player = player;
        this.locationX = player.x;
        this.locationY = player.y;
    }

    /** {@code initialize} (Batch.java:32-37): the bar's delay three ticks of milliseconds. */
    public void initialize(int totalBatch) {
        this.current = 0;
        this.delay = world.gameTick * 3;
        this.totalBatch = totalBatch;
        this.completed = false;
    }

    /** {@code start} (Batch.java:42-47). */
    public void start() {
        if (wantBatching() && totalBatch > 1) {
            player.send(new Outbound.ProgressBar(1, delay, totalBatch));
            showingBar = true;
        }
    }

    /**
     * {@code stop} (Batch.java:53-66): the bar closes three ticks on, by a server event ("Close Batch Bar",
     * a {@code SingleEvent} of no owner).
     */
    public void stop() {
        if (wantBatching() && showingBar) {
            // DelayedEvent's milliseconds as ticks rounded up (DelayedEvent.java:15-17).
            long ticks = (long) Math.ceil((double) delay / (double) world.gameTick);
            world.events.add(new GameEvent(null, "Close Batch Bar", GameEvent.Dedup.ALLOW_MULTIPLE, ticks) {
                @Override
                protected void run() {
                    player.send(new Outbound.ProgressBar(2, 0, 0));
                    stop();
                }
            });
            showingBar = false;
        }
        completed = true;
    }

    /**
     * {@code update} (Batch.java:72-92): a player off the batch's tile stops it, but on the first count of
     * an NPC operation (thieving), which may begin a tile off and moves the tile to the player's;
     * otherwise one more, the bar moved, and the batch stopped at its total.
     */
    public void update() {
        int xDiff = Math.abs(locationX - player.x);
        int yDiff = Math.abs(locationY - player.y);
        if (player.npcInteraction == Npc.Interaction.NPC_OP && current == 0 && xDiff <= 1 && yDiff <= 1) {
            locationX = player.x;
            locationY = player.y;
        }
        if (player.x != locationX || player.y != locationY) {
            stop();
            return;
        }
        current++;
        if (wantBatching() && showingBar) {
            player.send(new Outbound.ProgressBar(3, 0, current));
        }
        if (current == totalBatch) {
            stop();
        }
    }

    /** {@code setLocation}, content's {@code updatebatchlocation}. */
    public void setLocation(int x, int y) {
        this.locationX = x;
        this.locationY = y;
    }

    public Player player() {
        return player;
    }

    public boolean isFirstInBatch() {
        return current == 0;
    }

    public boolean isShowingBar() {
        return showingBar;
    }

    public boolean isComplete() {
        return completed;
    }

    private boolean wantBatching() {
        return world.config.custom().batchProgression();
    }
}
