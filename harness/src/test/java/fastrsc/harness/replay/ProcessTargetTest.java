package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a {@link ProcessTarget} makes of a child that goes wrong ({@link WaywardChild}): at the handshake, by dying,
 * hanging or answering with bytes that are no answer in a tick, and by failing or refusing a call; and what a replay's
 * status is then.
 */
class ProcessTargetTest {

    @TempDir
    Path dir;

    private static final ProcessTarget.Timeouts QUICK = new ProcessTarget.Timeouts(20_000, 20_000, 20_000, 1_000);

    private ProcessTarget launch(String way, ProcessTarget.Timeouts timeouts) {
        return ProcessTarget.launch(WaywardChild.command(way), dir.resolve(way + ".stderr.log"), timeouts);
    }

    /** A child of {@code way}, booted and standing before its first tick. */
    private ProcessTarget booted(String way) {
        ProcessTarget t = launch(way, QUICK);
        t.init(Map.of("data_root", dir.toString(), "log_dir", dir.toString()));
        t.start("test.conf", Map.of("lockstep", "true"));
        return t;
    }

    @Test
    void aChildThatPrintsOnItsOutputIsNoTarget() {
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> launch("prints", QUICK));
        assertTrue(e.getMessage().startsWith("the target process java answered the handshake with 53657276, not 52525402:"
                + " it does not speak the control protocol on its standard output: killed"), e.getMessage());
    }

    @Test
    void aChildOfAnotherVersionIsNoTarget() {
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> launch("newer", QUICK));
        assertTrue(e.getMessage().startsWith("the target process java speaks version 10 of the control protocol, the harness version 2: killed"),
                e.getMessage());
    }

    @Test
    void aChildThatNeverAnswersTheHandshakeIsKilled() {
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> launch("mute", new ProcessTarget.Timeouts(1_500, 1_000, 1_000, 1_000)));
        assertTrue(e.getMessage().startsWith("the target process java did not answer the handshake in 1500 ms: killed"), e.getMessage());
    }

    @Test
    void aChildThatExitsBeforeTheHandshakeSaysWhy() {
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> launch("leaves", QUICK));
        assertEquals("the target process java ended its output before the handshake (exit status 4); its standard error ends:"
                + " no such data root; standard error in " + dir.resolve("leaves.stderr.log"), e.getMessage());
    }

    @Test
    void aCommandThatIsNotThereDoesNotStart() {
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class,
                () -> ProcessTarget.launch(List.of(dir.resolve("no-such-server").toString()), dir.resolve("none.stderr.log"), QUICK));
        assertTrue(e.getMessage().startsWith("the target process " + dir.resolve("no-such-server") + " did not start: "), e.getMessage());
    }

    @Test
    void aChildThatDiesInATickFailsThatCallAndEveryLater() throws IOException {
        ProcessTarget t = booted("dies");
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> t.tickOnce(10_000));
        assertEquals("the target process java ended its output during tickOnce (exit status 134); its standard error ends:"
                + " thread 'game' panicked at src/world.rs:412: index out of bounds; standard error in " + dir.resolve("dies.stderr.log"),
                e.getMessage());
        ProcessTarget.Gone later = assertThrows(ProcessTarget.Gone.class, t::digest);
        assertTrue(later.getMessage().startsWith("digest: the target process java ended its output during tickOnce (exit status 134)"),
                later.getMessage());
        t.stop();
        t.close();
        assertTrue(Files.readString(dir.resolve("dies.stderr.log")).contains("panicked at src/world.rs:412"));
    }

    @Test
    void aChildThatNeverAnswersATickIsKilledPastTheTicksTimeAndTheGrace() {
        ProcessTarget t = booted("hangs");
        long t0 = System.nanoTime();
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> t.tickOnce(500));
        long ms = (System.nanoTime() - t0) / 1_000_000;
        assertTrue(e.getMessage().startsWith("the target process java did not answer tickOnce in 1500 ms: killed"), e.getMessage());
        assertTrue(ms >= 1_500 && ms < 15_000, ms + " ms");
        t.close();
    }

    @Test
    void anAnswerThatBreaksOffFailsTheCall() {
        ProcessTarget t = booted("half");
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> t.tickOnce(10_000));
        assertTrue(e.getMessage().startsWith("the target process java gave no answer to tickOnce (the stream ended after 1 of 9 bytes)"),
                e.getMessage());
        t.close();
    }

    @Test
    void anAnswerOfNoKnownStatusFailsTheCall() {
        ProcessTarget t = booted("status");
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> t.tickOnce(10_000));
        assertTrue(e.getMessage().startsWith("the target process java answered tickOnce with status 7: killed"), e.getMessage());
        t.close();
    }

    @Test
    void anAnswerWithBytesLeftOverFailsTheCall() {
        ProcessTarget t = booted("long");
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> t.tickOnce(10_000));
        assertTrue(e.getMessage().startsWith("the target process java answered tickOnce with bytes that do not parse (1 bytes too many): killed"),
                e.getMessage());
        t.close();
    }

    @Test
    void onlyABootMayBeRefused() {
        ProcessTarget refusing = launch("refuses", QUICK);
        refusing.init(Map.of());
        Target.Refusal r = assertThrows(Target.Refusal.class, () -> refusing.start("test.conf", Map.of()));
        assertEquals("no rules for the conf key want_custom_sprites", r.getMessage());
        refusing.close();
        ProcessTarget t = booted("refuses-tick");
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> t.tickOnce(10_000));
        assertTrue(e.getMessage().startsWith("the target process java refused tickOnce, which only init and start may be (not now): killed"),
                e.getMessage());
        t.close();
    }

    @Test
    void aFailedCallIsItsLineAndTheChildLivesOn() {
        ProcessTarget t = booted("fails");
        ProcessTarget.RemoteFailure e = assertThrows(ProcessTarget.RemoteFailure.class, () -> t.tickOnce(10_000));
        assertEquals("the tick threw: attempt to divide by zero", Failures.describe(e));
        assertEquals(1, t.port());
        t.stop();
        t.close();
    }

    private Verifier.FileResult verify(String way) throws IOException {
        StreamedReplayTest recording = new StreamedReplayTest();
        recording.dir = Files.createDirectories(dir.resolve("recording"));
        Verifier.Config config = new Verifier.Config(new Verifier.TargetSpec.Process(WaywardChild.command(way)),
                List.of(Files.createDirectories(dir.resolve("root"))), null, dir.resolve("logs"), null, false, false,
                ReplayDriver.Options.defaults(), Map.of(), false);
        try (Verifier v = new Verifier(config)) {
            return v.verify(recording.recording());
        }
    }

    @Test
    void aReplayWhoseTargetDiesIsFailedAtItsTick() throws IOException {
        Verifier.FileResult r = verify("dies");
        assertEquals(Verifier.Status.FAILED, r.status(), r.detail());
        assertTrue(r.detail().startsWith("at tick 1: fastrsc.harness.replay.ProcessTarget$Gone: the target process java ended its output"
                + " during tickOnce (exit status 134); its standard error ends: thread 'game' panicked at src/world.rs:412: index out of"
                + " bounds; standard error in " + dir.resolve("logs")), r.detail());
    }

    @Test
    void aReplayWhoseTargetFailsACallIsFailedInTheTargetsWords() throws IOException {
        Verifier.FileResult r = verify("fails");
        assertEquals(Verifier.Status.FAILED, r.status(), r.detail());
        assertTrue(r.detail().startsWith("at tick 1: the tick threw: attempt to divide by zero; "), r.detail());
    }

    @Test
    void aReplayWhoseTargetRefusesTheBootIsRefused() throws IOException {
        Verifier.FileResult r = verify("refuses");
        assertEquals(Verifier.Status.REFUSED, r.status(), r.detail());
        assertEquals("no rules for the conf key want_custom_sprites", r.detail());
    }

    @Test
    void aTargetThatIsNoTargetFailsBeforeAnyReplay() {
        Verifier.Config config = new Verifier.Config(new Verifier.TargetSpec.Process(WaywardChild.command("prints")), List.of(), null,
                dir.resolve("logs"), null, false, false, ReplayDriver.Options.defaults(), Map.of(), false);
        ProcessTarget.Gone e = assertThrows(ProcessTarget.Gone.class, () -> new Verifier(config));
        assertFalse(e.getMessage().isEmpty());
    }
}
