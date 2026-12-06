package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class BarMotionTest {

    private static final long FRAME = 16;

    @TempDir
    Path dir;

    @Test
    void a_bursty_download_fills_the_bar_evenly_never_back_and_to_the_end() {
        long t = 1_000_000;
        BarMotion bar = new BarMotion(0, t, t);
        bar.task(t);
        Random r = new Random(7);
        double reported = 0;
        double last = 0;
        double biggestBurst = 0;
        double biggestFrame = 0;
        long nextReport = t;
        while (reported < 1) {
            if (t >= nextReport) {
                double burst = r.nextInt(5) == 0 ? 0.04 + r.nextDouble() * 0.04 : r.nextDouble() * 0.01;
                reported = Math.min(1, reported + burst);
                biggestBurst = Math.max(biggestBurst, burst);
                bar.measured(reported);
                // A stall now and then, as a real download has.
                nextReport = t + (r.nextInt(8) == 0 ? 400 : 60);
            }
            double f = bar.fill(t);
            assertTrue(f >= last, "never back within a task: " + f + " after " + last);
            assertTrue(f <= reported, "never past what was reported");
            biggestFrame = Math.max(biggestFrame, f - last);
            last = f;
            assertFalse(bar.moving(t), "a measured task never moves without measuring");
            t += FRAME;
        }
        bar.measured(0.5);
        assertEquals(1.0, bar.target(), "a report lower than before is ignored");
        long end = t + 2_000;
        for (; t < end; t += FRAME) {
            double f = bar.fill(t);
            assertTrue(f >= last);
            last = f;
        }
        assertEquals(1.0, bar.fill(t), "the fill ends on what was reported");
        assertTrue(biggestFrame < biggestBurst / 4, "a burst spread over frames: " + biggestFrame + " a frame, bursts of " + biggestBurst);
    }

    @Test
    void a_quick_unmeasured_step_leaves_the_bar_as_it_is() {
        long t = 5_000;
        BarMotion bar = new BarMotion(0, t, t);
        for (long end = t + 350; t < end; t += FRAME) {
            assertFalse(bar.moving(t), "the release read, under the delay");
            assertEquals(0.0, bar.fill(t));
        }
        bar.task(t);
        bar.measured(0.3);
        for (long end = t + 1_000; t < end; t += FRAME) {
            assertFalse(bar.moving(t));
        }
        bar.measured(1);
        bar.waiting(t);
        long settled = -1;
        for (long end = t + 3_000; t < end; t += FRAME) {
            boolean moving = bar.moving(t);
            if (bar.fill(t) < 1) {
                assertFalse(moving, "the fill catches up before the bar moves without measuring");
            } else if (settled < 0) {
                settled = t;
            }
            if (moving) {
                break;
            }
        }
        assertTrue(bar.moving(t), "a wait past the delay moves the bar");
        bar.task(t);
        assertEquals(0.0, bar.fill(t), "the next task starts empty");
        assertFalse(bar.moving(t));
    }

    @Test
    void consecutive_waits_are_one_and_a_handed_over_bar_goes_on_from_its_predecessors() {
        long t = 10_000;
        BarMotion bar = new BarMotion(0, t, t);
        bar.waiting(t + 300);
        assertTrue(bar.moving(t + BarMotion.MOVING_AFTER_MS), "a second wait does not restart the delay");

        BarMotion late = new BarMotion(0, t, t);
        late.waitFrom(t + 300);
        assertFalse(late.moving(t + 300 + BarMotion.MOVING_AFTER_MS - 1), "a splash's wait counts from when it is seen");
        assertTrue(late.moving(t + 300 + BarMotion.MOVING_AFTER_MS));

        BarMotion next = new BarMotion(1, t, t + 200);
        assertEquals(1.0, next.fill(t + 200), "full, as the predecessor left it");
        assertFalse(next.moving(t + 200));
        assertTrue(next.moving(t + BarMotion.MOVING_AFTER_MS), "the predecessor's wait goes on");
        long moving = t + BarMotion.MOVING_AFTER_MS;
        assertEquals(bar.pass(moving + 123), next.pass(moving + 123), "the passes in step with the predecessor's");
        assertEquals(0.0, next.pass(moving), "a pass starts at the left");
    }

    @Test
    void a_task_begun_while_the_bar_moves_shows_its_fill_once_the_pass_has_left() {
        long t = 20_000;
        BarMotion bar = new BarMotion(0, t, t);
        long moving = t + BarMotion.MOVING_AFTER_MS;
        assertTrue(bar.moving(moving + 300));
        bar.task(moving + 300);
        bar.measured(0.5);
        for (long u = moving + 300; u < moving + BarMotion.PASS_MS; u += FRAME) {
            assertTrue(bar.moving(u), "the pass goes on");
            assertEquals(0.0, bar.fill(u), "the fill waits for it");
        }
        long after = moving + BarMotion.PASS_MS;
        assertFalse(bar.moving(after));
        assertTrue(bar.fill(after + 100) > 0, "then fills");
    }

    @Test
    void a_hidden_bar_shows_for_a_task_and_goes_once_full() {
        long t = 30_000;
        BarMotion bar = BarMotion.hidden(t);
        assertFalse(bar.shown(t));
        assertTrue(bar.still(t), "nothing to draw while hidden");
        for (long end = t + 1_000; t < end; t += FRAME) {
            assertFalse(bar.moving(t), "hidden, it never moves on its own");
        }
        bar.task(t);
        assertTrue(bar.shown(t));
        bar.measured(1);
        bar.idle(t);
        assertTrue(bar.shown(t + FRAME), "the fill catches up first");
        assertFalse(bar.shown(t + 3_000), "then the bar goes");
        assertFalse(bar.moving(t + 3_000));
    }

    @Test
    void several_installs_are_one_measure_weighted_by_size() {
        Release.Artifact jar = new Release.Artifact("any", "any", "v1", "fastrsc-launcher.jar", "aa", 1_000);
        Release.Artifact runtime = new Release.Artifact("linux", "x64", "v1", "runtime-linux-x64.zip", "bb", 9_000);
        Release.Artifact other = new Release.Artifact("any", "any", "v1", "client.zip", "cc", 5_000);
        List<Double> seen = new ArrayList<>();
        Installer.Progress p = Installer.across(List.of(jar, runtime), seen::add);
        p.at(jar, 0.5);
        p.at(jar, 1);
        p.at(other, 1);
        p.at(runtime, 0.5);
        p.at(runtime, 1);
        assertEquals(List.of(0.05, 0.1, 0.55, 1.0), seen);
    }

    @Test
    void checking_and_unpacking_are_measured_to_the_end() throws IOException {
        Path zip = dir.resolve("a.zip");
        Random r = new Random(1);
        try (ZipOutputStream out = new ZipOutputStream(Files.newOutputStream(zip))) {
            for (int i = 0; i < 20; i++) {
                out.putNextEntry(new ZipEntry("lib/f" + i));
                byte[] b = new byte[40_000];
                r.nextBytes(b);
                out.write(b);
                out.closeEntry();
            }
        }
        List<Double> unpacked = new ArrayList<>();
        Installer.unzip(zip, dir.resolve("into"), unpacked::add);
        assertTrue(unpacked.size() > 10, "unpacking measured as it goes");
        for (int i = 1; i < unpacked.size(); i++) {
            assertTrue(unpacked.get(i) >= unpacked.get(i - 1));
        }
        assertEquals(1.0, unpacked.getLast());

        Release.Artifact a = new Release.Artifact("any", "any", "v1", "a.zip", Installer.sha256(zip), Files.size(zip));
        List<Double> checked = new ArrayList<>();
        Installer.check(zip, a, checked::add);
        assertEquals(1.0, checked.getLast());
    }
}
