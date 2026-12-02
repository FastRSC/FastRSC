package fastrsc.harness.compare;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecWriter;
import fastrsc.server.Settings;
import fastrsc.server.digest.Digest;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One draw too many on fastrsc's side, against a recording that keeps a summary per purpose (format 3's TICK_END).
 * fastrsc's NPC phase runs on a seeded Uranium world with no players, so every idle NPC draws {@code npc-roam-start}
 * each tick: thousands of streams a tick, as in the U193 corpora. The world runs twice from one seed, its digests taken
 * as {@code digest()} gives them to a replay. The clean run is the recording, written with its rows summarised as the
 * reference's recorder writes them; in the other, one NPC's {@code npc-roam-start} stream draws once more in tick
 * {@link #EXTRA}. The comparison stops at that tick and names the purpose; the clean run's rows, as a replay with
 * {@code --out} writes them, then name the stream and its first differing draw. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class ExtraDrawTest {

    private static final int TICKS = 30;
    private static final long EXTRA = 20;

    @TempDir
    Path dir;

    private static Path dataRoot() {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        return Path.of(root);
    }

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /** The digest after the world's last tick (or its boot) as a replay reads it from {@code digest()}. */
    private static RecordCodec.ServerDigest digest(GameWorld world, Digest digest) {
        List<Streams.Row> rows = world.streams.drawn(true);
        long[] hashes = digest.compute(world, List.of(), rows, null);
        return RecordCodec.parseServerDigest(Digest.encode(world.tick(), world.wallTime(), hashes, rows));
    }

    /** The world's digests from its boot through tick {@link #TICKS}; {@code extraOwner} draws once more in {@link #EXTRA}, -1 none. */
    private static List<RecordCodec.ServerDigest> run(Path root, long extraOwner) throws IOException {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf"))
                .read(root.resolve("uranium.conf")), root, "uranium.conf");
        GameWorld world = new GameWorld(config, WorldImage.build(root, config), Streams.seeded(1), 0, config.game().gameTick());
        world.populate();
        NpcAi ai = ai(world);
        Digest digest = new Digest();
        List<RecordCodec.ServerDigest> out = new ArrayList<>();
        out.add(digest(world, digest));
        for (long k = 1; k <= TICKS; k++) {
            world.advanceTick();
            if (k == EXTRA && extraOwner >= 0) {
                world.streams.stream(Purpose.NPC_ROAM_START, extraOwner).nextInt(8);
            }
            ai.process();
            out.add(digest(world, digest));
        }
        return out;
    }

    /** The digests as a recording: INIT with its rows, each TICK_END with its rows or, {@code grouped}, their summaries. */
    private Path write(String name, List<RecordCodec.ServerDigest> digests, boolean grouped) throws IOException {
        Leases l = new Leases().meta();
        long[] last = null;
        for (RecordCodec.ServerDigest d : digests) {
            int mask = 0;
            List<Long> changed = new ArrayList<>();
            for (int c = 0; c < d.hashes().length; c++) {
                if (last == null || last[c] != d.hashes()[c]) {
                    mask |= 1 << c;
                    changed.add(d.hashes()[c]);
                }
            }
            DigestFrame f = new DigestFrame(d.tick(), d.nowMs(), mask, changed.stream().mapToLong(Long::longValue).toArray(),
                    new DigestFrame.Rows(d.rng()));
            if (last == null) {
                l.records.add(new Rec.Init(f));
            } else {
                l.records.add(new Rec.TickStart(d.tick()));
                l.records.add(new Rec.TickEnd(grouped ? f.grouped() : f));
            }
            last = d.hashes();
        }
        return l.write(dir.resolve(name), RrecWriter.Options.recording());
    }

    @Test
    void anExtraDrawIsCaughtAtItsTickAndPurposeAndTheRowsNameItsStream() throws IOException {
        Path root = dataRoot();
        List<RecordCodec.ServerDigest> clean = run(root, -1);
        RecordCodec.ServerDigest atExtra = clean.get((int) EXTRA);
        List<DigestFrame.RngRow> roamStarts = atExtra.rng().stream().filter(r -> r.purpose().equals(Purpose.NPC_ROAM_START)).toList();
        assertTrue(roamStarts.size() > 1000, "every idle NPC draws npc-roam-start: " + roamStarts.size());
        DigestFrame.RngRow victim = roamStarts.get(roamStarts.size() / 2);
        for (RecordCodec.ServerDigest d : clean) {
            long sum = 0;
            for (DigestFrame.RngGroup g : new DigestFrame.Rows(d.rng()).groups()) {
                sum += g.sum();
            }
            assertEquals(d.hashes()[DigestFrame.RNG_CATEGORY], sum, "the summaries add up to fastrsc's category 13 at tick " + d.tick());
        }

        Path recording = write("recording.rrec", clean, true);
        Path cleanRows = write("clean-rows.rrec", clean, false);
        assertTrue(Files.size(recording) * 10 < Files.size(cleanRows),
                "summaries " + Files.size(recording) + " B against rows " + Files.size(cleanRows) + " B");
        OfflineDiff.Result same = OfflineDiff.run(recording, write("again.rrec", run(root, -1), false), List.of());
        assertTrue(same.same(), () -> same.report().text());

        Path extra = write("extra.rrec", run(root, victim.owner()), false);
        DivergenceReport report = OfflineDiff.run(recording, extra, List.of()).report();
        assertEquals(EXTRA, report.tick(), report.text());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class,
                report.findings().stream().filter(f -> f instanceof Finding.Digest).findFirst().orElseThrow(), report.text());
        // The extra draw shifts the stream's own draw of the tick, which may start a walk and draw npc-roam too.
        assertTrue(d.rng().contains(new Finding.RngDiff.Group(Purpose.NPC_ROAM_START, roamStarts.size(), roamStarts.size())),
                report.text());
        assertEquals(EXTRA - 1, report.rngAgreedThrough());
        assertTrue(report.text().contains("npc-roam-start " + roamStarts.size() + " / " + roamStarts.size()
                + " streams, their rows differ"), report.text());

        DivergenceReport rows = OfflineDiff.run(cleanRows, extra, List.of()).report();
        assertEquals(EXTRA, rows.tick(), rows.text());
        Finding.Digest r = assertInstanceOf(Finding.Digest.class,
                rows.findings().stream().filter(f -> f instanceof Finding.Digest).findFirst().orElseThrow(), rows.text());
        assertTrue(r.rng().contains(new Finding.RngDiff.Row(Purpose.NPC_ROAM_START, victim.owner(), victim.counter(),
                victim.counter() + 1)), rows.text());
        assertFalse(rows.text().contains("rrec diff the two"), rows.text());
    }
}
