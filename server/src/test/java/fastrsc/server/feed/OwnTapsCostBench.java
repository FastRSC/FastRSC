package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the owner taps (docs/2026-11-24-world-map.md §7.5) cost the game thread a tick at 2,000 players and every NPC
 * of the Uranium world, every player tapped by a link of its own: the flushes' time with the taps' copies against
 * without, the cleanup's {@link OwnTaps#tick}, and the bytes a link is handed a tick. A tenth of the players walk each
 * tick, a fiftieth are hit and chat, a tenth of the NPCs move. Prints a table; tagged {@code soak}, so it runs only in
 * {@code soakTest}. Needs {@code -Dfastrsc.dataRoot}. A deliberate deviation (design §2, D-map-link).
 */
@Tag("soak")
class OwnTapsCostBench {

    private static final int PLAYERS = 2_000;
    private static final int WARM = 500;
    private static final int TICKS = 1_500;

    @Test
    void costPerTick() throws Exception {
        TapWorld w = new TapWorld("uranium.conf");
        try {
            w.world.populate();
            Random r = new Random(1);
            List<Player> players = new ArrayList<>();
            for (int i = 0; i < PLAYERS; i++) {
                Player p = w.join("p" + i, i + 1, 60 + r.nextInt(600), 100 + r.nextInt(3000), 10010);
                p.resetWornItems();
                players.add(p);
            }
            AtomicLong handed = new AtomicLong();
            AtomicLong frames = new AtomicLong();
            List<OwnTaps.Viewer> viewers = new ArrayList<>();
            OwnTaps.Out out = (world, slot, kind, payload) -> {
                handed.addAndGet(payload.length);
                frames.incrementAndGet();
            };
            StringBuilder table = new StringBuilder();
            table.append(String.format("owner taps cost: %d players, all tapped, one link each; %d ticks measured after %d%n", PLAYERS,
                    TICKS, WARM));
            table.append(String.format("%-10s %14s %14s %16s%n", "taps", "flushes µs", "taps.tick µs", "B/link/tick"));
            for (boolean tapped : new boolean[] {false, true}) {
                if (tapped) {
                    for (Player p : players) {
                        OwnTaps.Viewer v = new OwnTaps.Viewer(out);
                        v.set(1, new String[] {p.username});
                        w.taps.due(v);
                        viewers.add(v);
                    }
                }
                long flushNs = 0;
                long tickNs = 0;
                long bytesFrom = 0;
                for (int t = 0; t < WARM + TICKS; t++) {
                    boolean measured = t >= WARM;
                    change(w, players, t);
                    w.view.startUpdates();
                    long f = 0;
                    for (Player p : players) {
                        w.view.sendUpdatePackets(p);
                        long f0 = System.nanoTime();
                        byte[] lent = p.out.lend();
                        f += System.nanoTime() - f0;
                        p.out.giveBack.accept(lent);
                    }
                    long t0 = System.nanoTime();
                    w.cleanup();
                    long t1 = System.nanoTime();
                    if (t == WARM) {
                        Thread.sleep(500);
                        bytesFrom = handed.get();
                    }
                    if (measured) {
                        flushNs += f;
                        tickNs += t1 - t0;
                    }
                }
                Thread.sleep(500);
                long perLink = tapped ? (handed.get() - bytesFrom) / TICKS / PLAYERS : 0;
                table.append(String.format("%-10s %14.1f %14.1f %16d%n", tapped ? "all" : "none", flushNs / 1e3 / TICKS,
                        tickNs / 1e3 / TICKS, perLink));
            }
            assertEquals(PLAYERS, w.taps.tapped(), "every player tapped");
            System.out.print(table);
        } finally {
            w.taps.close();
        }
    }

    /** A tenth of the players step, a fiftieth are hit and chat, a tenth of the NPCs step; the last tick's NPC flags reset. */
    private static void change(TapWorld w, List<Player> players, int t) {
        for (int i = 0; i < w.world.npcCount; i++) {
            Npc n = w.world.npcs[i];
            if (n != null) {
                n.hasMoved = false;
                n.spriteChanged = false;
                n.damageUpdate = Mob.NO_DAMAGE;
                n.chat = null;
            }
        }
        for (int i = t % 10; i < players.size(); i += 10) {
            Player p = players.get(i);
            w.step(p, p.x + ((t / 10 & 1) == 0 ? 1 : -1), p.y, (t / 10 & 1) == 0 ? 2 : 6);
        }
        for (int i = t % 50; i < players.size(); i += 50) {
            Player p = players.get(i);
            p.damageUpdate = 1;
            p.chat = Mob.ChatLine.typed("hello", null, false);
        }
        for (int i = t % 10; i < w.world.npcCount; i += 10) {
            Npc n = w.world.npcs[i];
            if (n != null) {
                w.step(n, n.x + ((t / 10 & 1) == 0 ? 1 : -1), n.y, (t / 10 & 1) == 0 ? 2 : 6);
            }
        }
    }
}
