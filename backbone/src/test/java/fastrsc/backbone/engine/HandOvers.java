package fastrsc.backbone.engine;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import java.util.zip.GZIPInputStream;

/**
 * What the kill harness and the soak share: a trade driven to its confirms, a Telekinetic Grab's race with a pickup, a
 * death to an NPC and its pile taken, a wait that rides out a restart, the audit log read.
 */
final class HandOvers {

    static final int TRADE_REQUEST = 142;
    static final int TRADE_OFFER = 46;
    static final int TRADE_ACCEPT = 55;
    static final int TRADE_CONFIRM = 104;
    static final int TELEKINETIC_GRAB = 16;
    static final int AIR_RUNE = 33;
    static final int LAW_RUNE = 42;
    static final int GOBLIN = 62;

    private HandOvers() {}

    /** Both players' trade screens through to the confirms, the giver offering {@code amount} of {@code item}. */
    static void trade(KilledWorld w, Client giver, Client taker, int item, int amount) throws Exception {
        giver.send(TRADE_REQUEST, KilledWorld.shorts(w.index(taker)));
        w.pass(Duration.ofSeconds(1));
        taker.send(TRADE_REQUEST, KilledWorld.shorts(w.index(giver)));
        w.pass(Duration.ofMillis(1_500));
        giver.send(TRADE_OFFER, KilledWorld.offer(item, amount));
        w.pass(Duration.ofMillis(1_500));
        giver.send(TRADE_ACCEPT);
        taker.send(TRADE_ACCEPT);
        w.pass(Duration.ofMillis(1_500));
        giver.send(TRADE_CONFIRM);
        taker.send(TRADE_CONFIRM);
    }

    /**
     * {@code giver}'s drop of slot 0 at its tile, {@code x}, {@code y}, grabbed by {@code caster}'s Telekinetic Grab from
     * the next tile once it is public, while {@code picker}, standing on it, asks to take it in the same moment: whoever
     * the world serves first gets it, and the other's try finds it gone (Magic.telekineticGrab, {@code item.removed}).
     * A player's drop is its own for 64 s of game time (GroundItem.java:129, :165); the caster sees it once it is not.
     */
    static void telegrabRace(KilledWorld w, Client giver, Client caster, Client picker, int item, int x, int y) throws Exception {
        w.pass(Duration.ofSeconds(2));
        w.drop(giver, 0);
        untilSeen(w, caster, item, Duration.ofSeconds(100));
        int cast = caster.seen.packChanges();
        int took = picker.seen.packChanges();
        for (int i = 0; i < 15 && caster.seen.packChanges() == cast && picker.seen.packChanges() == took; i++) {
            w.castOnGroundItem(caster, TELEKINETIC_GRAB, x, y, item);
            w.take(picker, x, y, item);
            w.pass(Duration.ofSeconds(2));
        }
        if (caster.seen.packChanges() == cast && picker.seen.packChanges() == took) {
            throw new AssertionError("neither the grab nor the pickup took item " + item + "; " + caster.seen.describe() + w.said());
        }
    }

    /**
     * {@code victim}, at one hit, attacks goblins until one kills it; {@code taker} takes {@code item} from where it
     * lies once its client sees it, which is once the pile is anyone's.
     */
    static void deathToAnNpc(KilledWorld w, Client victim, Client taker, int item) throws Exception {
        w.pass(Duration.ofSeconds(2));
        for (int i = 0; i < 20 && !victim.seen.died(); i++) {
            w.attackNpc(victim, w.npc(victim, GOBLIN));
            w.pass(Duration.ofSeconds(8));
        }
        w.died(victim);
        untilSeen(w, taker, item, Duration.ofSeconds(100));
        w.fetch(taker, item);
    }

    /** Until {@code c}'s client sees {@code item} on the ground: one it may take. */
    static void untilSeen(KilledWorld w, Client c, int item, Duration within) throws Exception {
        long deadline = System.nanoTime() + within.toNanos();
        while (c.seen.lying(item) == null) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError(c.name + " never saw item " + item + " on the ground; " + c.seen.describe() + w.said());
            }
            w.pass(Duration.ofSeconds(1));
        }
    }

    /** {@code check}, false while the database cannot be reached: a restart the test makes. */
    static KilledWorld.Check held(KilledWorld.Check check) {
        return () -> {
            try {
                return check.holds();
            } catch (IllegalStateException e) {
                return false;
            }
        };
    }

    /**
     * The audit logs' lines of {@code kind} flushed at or after {@code fromMs} (the wall clock, their second column), each
     * split at its tabs, file by file in name order.
     */
    static List<String[]> auditLines(List<Path> audits, String kind, long fromMs) throws IOException {
        List<String[]> out = new ArrayList<>();
        for (Path dir : audits) {
            if (!Files.isDirectory(dir)) {
                continue;
            }
            List<Path> files;
            try (Stream<Path> s = Files.list(dir)) {
                files = s.filter(f -> f.toString().endsWith(".audit") || f.toString().endsWith(".audit.gz")).sorted().toList();
            }
            for (Path f : files) {
                byte[] bytes;
                try (InputStream in = f.toString().endsWith(".gz") ? new GZIPInputStream(Files.newInputStream(f)) : Files.newInputStream(f)) {
                    bytes = in.readAllBytes();
                }
                for (String line : new String(bytes, StandardCharsets.UTF_8).split("\n")) {
                    if (line.startsWith(kind + "\t")) {
                        String[] cols = line.split("\t", -1);
                        if (Long.parseLong(cols[1]) >= fromMs) {
                            out.add(cols);
                        }
                    }
                }
            }
        }
        return out;
    }
}
