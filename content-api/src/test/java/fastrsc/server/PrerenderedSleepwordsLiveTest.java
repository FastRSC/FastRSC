package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.stream.Stream;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Prerendered sleep words on a live Uranium world whose data root holds them ({@code conf/server/data/sleepwords} and
 * {@code specialsleepwords}, Server.java:391-401): what a custom and an authentic client asleep are sent
 * (CaptchaGenerator.java:49-74), the answer checked against the file's name (SleepHandler.java:38-64), and the
 * moderators' queued words ({@code ::queuesleepword}, {@code ::queuesleepwordspecial}, {@code ::listspecialsleepwords},
 * Moderator.java:1100-1168). The data root is the test's own: the shared one's files linked, the images added. The
 * authentic client is the custom one given 235's profile on the game thread, its answers given there. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class PrerenderedSleepwordsLiveTest {

    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final String UNKNOWN = "sleep_!INCORRECT!zzz_someone_2.png";
    private static final String KNOWN = "sleep_apple_someone_1.png";
    private static final String SPECIAL_ANY = "sleep_!ACCEPTANY!how_many_planes__special.png";
    private static final String SPECIAL_KNOWN = "sleep_thirteen__special.png";

    /** A custom client asleep is sent the file's bytes; a wrong word is told so, the file's word wakes it. */
    @Test
    void aCustomClientIsSentTheFileAndWakesAtItsWord(@TempDir Path dir) throws Exception {
        Path root = dataRoot(dir, Map.of(KNOWN, 150), Map.of());
        byte[] file = Files.readAllBytes(sleepwords(root).resolve(KNOWN));
        try (ContentLiveWorld live = ContentLiveWorld.bootOn(root, dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("sleeper", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("sleeper")) {
            live.ticks(2);
            on(live, "sleeper", (world, p) -> world.sleep.enterSleep(p));
            ContentLiveWorld.waitFor(() -> count(client.text(), latin(file)) == 1, "the sleep word's file");
            client.send(45, "pear\n".getBytes(StandardCharsets.ISO_8859_1));
            ContentLiveWorld.waitFor(() -> count(client.text(), latin(file)) == 2, "the word again after a wrong answer");
            assertTrue(live.<Boolean>of("sleeper", p -> p.sleeping), "still asleep");
            client.send(45, "Apple\n".getBytes(StandardCharsets.ISO_8859_1));
            ContentLiveWorld.waitFor(() -> client.text().contains("You wake up - feeling refreshed"), "the wake up");
            assertFalse(live.<Boolean>of("sleeper", p -> p.sleeping), "awake");
        }
    }

    /**
     * An authentic client asleep is sent the image in its run-length format (CaptchaGenerator.java:66-70, :259-296):
     * here a first row all clear, one run of 255, and each later row its first 200 pixels unlike the ones above, 200
     * runs of none, then 55 alike. The file's word wakes it.
     */
    @Test
    void anAuthenticClientIsSentTheRunLengthImageAndWakesAtItsWord(@TempDir Path dir) throws Exception {
        Path root = dataRoot(dir, Map.of(KNOWN, 200), Map.of());
        ByteArrayOutputStream expected = new ByteArrayOutputStream();
        expected.write(255);
        for (int y = 1; y < 40; y++) {
            expected.write(new byte[200]);
            expected.write(55);
        }
        try (ContentLiveWorld live = ContentLiveWorld.bootOn(root, dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("sleeper", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("sleeper")) {
            live.ticks(2);
            assertArrayEquals(expected.toByteArray(), live.call(world -> world.sleep.captcha().prerendered(0).rle()));
            on(live, "sleeper", (world, p) -> {
                p.profile = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
                world.sleep.enterSleep(p);
            });
            ContentLiveWorld.waitFor(() -> client.text().contains(latin(expected.toByteArray())), "the run-length image");
            // Both answers in one pass of the game thread: the wrong one's next word, a second on, puts the player
            // back to sleep whatever happened since (SleepHandler.java:102-109).
            boolean[] asleep = live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash("sleeper"));
                world.sleep.sleepWord(p, "pear");
                boolean afterWrong = p.sleeping;
                world.sleep.sleepWord(p, "apple");
                return new boolean[] {afterWrong, p.sleeping};
            });
            assertTrue(asleep[0], "still asleep after a wrong word");
            assertFalse(asleep[1], "awake");
        }
    }

    /**
     * A moderator queues an ordinary word and a special one for a player (Moderator.java:1128-1147) and lists the
     * special ones (:1150-1168). The player's next sleep is sent the queued file with no draw, the moderator told
     * (CaptchaGenerator.java:52-63), and told of each answer (SleepHandler.java:65-70, :82-85); a right answer empties
     * the queue, as do more than two wrong ones, which wake the player (:86-91); a player logging out with a word
     * queued is reported (Player.java:1023-1029).
     */
    @Test
    void aModeratorsQueuedWordIsThePlayersNextSleep(@TempDir Path dir) throws Exception {
        Path root = dataRoot(dir, Map.of(KNOWN, 150, UNKNOWN, 60), Map.of(SPECIAL_ANY, 90, SPECIAL_KNOWN, 120));
        byte[] known = Files.readAllBytes(sleepwords(root).resolve(KNOWN));
        byte[] special = Files.readAllBytes(sleepwords(root).resolveSibling("specialsleepwords").resolve(SPECIAL_KNOWN));
        try (ContentLiveWorld live = ContentLiveWorld.bootOn(root, dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("sleeper", USER, 121, 648),
                new ContentLiveWorld.Character("leaver", USER, 122, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client client = live.logIn("sleeper");
                ContentLiveWorld.Client leaver = live.logIn("leaver")) {
            live.ticks(2);
            staff.command("listspecialsleepwords");
            ContentLiveWorld.waitFor(() -> staff.text().contains("@mag@0@whi@ how_many_planes%@mag@1@whi@ thirteen%"), "the list");

            // The file names sort the unknown word first: index 1 is the known one.
            staff.command("qs sleeper 0");
            ContentLiveWorld.waitFor(() -> staff.text().contains("'s next sleepword will be @cya@" + UNKNOWN
                    + "@whi@ with correct guess: @cya@-null-"), "the unknown word queued");
            staff.command("queuesleepword sleeper 1");
            ContentLiveWorld.waitFor(() -> staff.text().contains("'s next sleepword will be @cya@" + KNOWN
                    + "@whi@ with correct guess: @cya@apple"), "the known word queued");
            staff.command("qss sleeper 1");
            ContentLiveWorld.waitFor(() -> staff.text().contains("'s next sleepword will be @cya@" + SPECIAL_KNOWN
                    + "@whi@ with correct guess: @cya@thirteen"), "the special word queued");

            long drawsBefore = draws(live);
            sleep(live);
            ContentLiveWorld.waitFor(() -> client.text().contains(latin(special)), "the queued special file");
            ContentLiveWorld.waitFor(() -> staff.text().contains(" is now seeing your queued sleepword..."), "the moderator told");
            assertEquals(drawsBefore, draws(live), "a queued word draws nothing");
            client.send(45, "twelve\n".getBytes(StandardCharsets.ISO_8859_1));
            ContentLiveWorld.waitFor(() -> staff.text().contains(" incorrectly guessed @cya@twelve@whi@ for sleepword @cya@"
                    + SPECIAL_KNOWN), "the wrong answer reported");
            ContentLiveWorld.waitFor(() -> count(client.text(), latin(special)) == 2, "the queued word again");
            client.send(45, "thirteen\n".getBytes(StandardCharsets.ISO_8859_1));
            ContentLiveWorld.waitFor(() -> staff.text().contains(" correctly guessed @cya@thirteen@whi@ for sleepword @cya@"
                    + SPECIAL_KNOWN), "the right answer reported");
            ContentLiveWorld.waitFor(() -> client.text().contains("You wake up - feeling refreshed"), "the wake up");
            assertTrue(live.<Boolean>of("sleeper", p -> ((fastrsc.server.player.Captcha.Queue) p.content).queued() == null), "the queue emptied");

            staff.command("qs leaver 1");
            ContentLiveWorld.waitFor(() -> count(staff.text(), "@whi@ with correct guess: @cya@apple") == 2, "queued for the leaver");
            leaver.send(102);
            ContentLiveWorld.waitFor(() -> staff.text().contains(" logged out!!"), "the logout reported");

            // More than two wrong answers so far: the fourth wakes the player and empties the queue. All in one pass of
            // the game thread, since each wrong answer's next word puts the player back to sleep later.
            staff.command("qs sleeper 1");
            ContentLiveWorld.waitFor(() -> count(staff.text(), "@whi@ with correct guess: @cya@apple") == 3, "queued again");
            sleep(live);
            ContentLiveWorld.waitFor(() -> client.text().contains(latin(known)), "the queued ordinary file");
            int wakes = count(client.text(), "You wake up - feeling refreshed");
            String state = live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash("sleeper"));
                StringBuilder b = new StringBuilder();
                for (int i = 0; i < 4; i++) {
                    b.append(p.sleeping ? "asleep " : "awake ");
                    world.sleep.sleepWord(p, "pear");
                }
                return b.append(p.sleeping ? "asleep" : "awake").append(", tries ").append(p.incorrectSleepTries)
                        .append(((fastrsc.server.player.Captcha.Queue) p.content).queued() == null ? ", queue empty" : ", queued").toString();
            });
            assertEquals("asleep asleep asleep asleep awake, tries 0, queue empty", state);
            ContentLiveWorld.waitFor(() -> count(client.text(), "You wake up - feeling refreshed") == wakes + 1, "the wake up");
            ContentLiveWorld.waitFor(() -> count(staff.text(), " incorrectly guessed @cya@pear@whi@ for sleepword @cya@" + KNOWN) == 4,
                    "each wrong answer reported");
        }
    }

    /**
     * On a world with special words and no ordinary ones, a queued word that accepts any answer wakes the player and
     * its moderator is told, where upstream throws reading the empty list of ordinary words for its log
     * (SleepHandler.java:59), a deliberate deviation (design §2, U166).
     */
    @Test
    void anAcceptAnyWordWakesThePlayerOnAWorldOfSpecialWordsOnly(@TempDir Path dir) throws Exception {
        Path root = dataRoot(dir, Map.of(), Map.of(SPECIAL_ANY, 90));
        byte[] special = Files.readAllBytes(sleepwords(root).resolveSibling("specialsleepwords").resolve(SPECIAL_ANY));
        try (ContentLiveWorld live = ContentLiveWorld.bootOn(root, dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("sleeper", USER, 121, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client client = live.logIn("sleeper")) {
            live.ticks(2);
            staff.command("qs sleeper 0");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Server is not using prerendered sleepwords."), "no ordinary words");
            staff.command("qss sleeper 0");
            ContentLiveWorld.waitFor(() -> staff.text().contains("'s next sleepword will be @cya@" + SPECIAL_ANY
                    + "@whi@ with correct guess: @cya@-null-"), "the special word queued");
            sleep(live);
            ContentLiveWorld.waitFor(() -> client.text().contains(latin(special)), "the queued special file");
            client.send(45, "seven\n".getBytes(StandardCharsets.ISO_8859_1));
            ContentLiveWorld.waitFor(() -> staff.text().contains(" correctly guessed @cya@seven@whi@ for sleepword @cya@" + SPECIAL_ANY),
                    "the answer reported");
            ContentLiveWorld.waitFor(() -> client.text().contains("You wake up - feeling refreshed"), "the wake up");
            assertFalse(live.<Boolean>of("sleeper", p -> p.sleeping), "awake");
            assertTrue(live.<Boolean>of("sleeper", p -> ((fastrsc.server.player.Captcha.Queue) p.content).queued() == null), "the queue emptied");
        }
    }

    /**
     * Two worlds in one JVM, their data roots holding other sleep words: each lists, queues and sends its own, and a
     * world without ordinary words refuses them while the other, running, has them.
     */
    @Test
    void twoWorldsInOneJvmEachServeTheirOwnWords(@TempDir Path dirA, @TempDir Path dirB) throws Exception {
        Path rootA = dataRoot(dirA, Map.of(KNOWN, 150), Map.of(SPECIAL_KNOWN, 120));
        Path rootB = dataRoot(dirB, Map.of(), Map.of(SPECIAL_ANY, 90));
        byte[] known = Files.readAllBytes(sleepwords(rootA).resolve(KNOWN));
        try (ContentLiveWorld a = ContentLiveWorld.bootOn(rootA, dirA, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("sleeper", USER, 121, 648));
                ContentLiveWorld b = ContentLiveWorld.bootOn(rootB, dirB, "uranium.conf", Map.of(),
                        new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("sleeper", USER, 121, 648));
                ContentLiveWorld.Client staffA = a.logIn("staffer");
                ContentLiveWorld.Client sleeperA = a.logIn("sleeper");
                ContentLiveWorld.Client staffB = b.logIn("staffer");
                ContentLiveWorld.Client sleeperB = b.logIn("sleeper")) {
            a.ticks(2);
            b.ticks(2);
            for (int round = 0; round < 2; round++) {
                int n = round + 1;
                staffA.command("listspecialsleepwords");
                staffB.command("listspecialsleepwords");
                ContentLiveWorld.waitFor(() -> count(staffA.text(), "@mag@0@whi@ thirteen%") == n, "world A's list");
                ContentLiveWorld.waitFor(() -> count(staffB.text(), "@mag@0@whi@ how_many_planes%") == n, "world B's list");
                staffB.command("qs sleeper 0");
                staffA.command("qs sleeper 0");
                ContentLiveWorld.waitFor(() -> count(staffA.text(), "'s next sleepword will be @cya@" + KNOWN) == n, "world A's word queued");
                ContentLiveWorld.waitFor(() -> count(staffB.text(), "Server is not using prerendered sleepwords.") == n, "world B refuses");
            }
            assertFalse(staffA.text().contains("how_many_planes"), "world A lists none of world B's");
            assertFalse(staffB.text().contains("thirteen"), "world B lists none of world A's");
            assertFalse(staffA.text().contains("Server is not using"), "world A refuses nothing");
            sleep(a);
            sleep(b);
            ContentLiveWorld.waitFor(() -> sleeperA.text().contains(latin(known)), "world A's file");
            b.ticks(2);
            assertFalse(sleeperB.text().contains(latin(known)), "world B sends none of world A's");
            assertEquals(1, (int) a.<Integer>call(world -> world.sleep.captcha().prerendered().size()));
            assertEquals(0, (int) b.<Integer>call(world -> world.sleep.captcha().prerendered().size()));
        }
    }

    /**
     * On a data root without the images nothing is in use: the commands refuse (Moderator.java:1131-1133, :1137-1139)
     * and an authentic client asleep is sent the fixed image of "asleep" (CaptchaGenerator.java:76-81).
     */
    @Test
    void aWorldWithoutTheFilesRefusesTheQueue(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer")) {
            live.ticks(2);
            staff.command("qs staffer 0");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Server is not using prerendered sleepwords."), "the refusal");
            staff.command("qss staffer 0");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Server is not using special prerendered sleepwords."),
                    "the special refusal");
            on(live, "staffer", (world, p) -> {
                p.profile = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
                world.sleep.enterSleep(p);
            });
            assertEquals("asleep", live.of("staffer", p -> p.sleepword));
        }
    }

    /** {@code work} on the game thread, with the world and the logged-in player of that name. */
    private static void on(ContentLiveWorld live, String name, BiConsumer<GameWorld, Player> work) throws Exception {
        live.call(world -> {
            work.accept(world, world.onlinePlayer.apply(Logins.usernameToHash(name)));
            return null;
        });
    }

    private static void sleep(ContentLiveWorld live) throws Exception {
        on(live, "sleeper", (world, p) -> world.sleep.enterSleep(p));
    }

    /** The draws the sleeper's sleep word stream has made. */
    private static long draws(ContentLiveWorld live) throws Exception {
        return live.call(world -> world.streams.stream("sleepword", Logins.usernameToHash("sleeper")).counter());
    }

    private static String latin(byte[] bytes) {
        return new String(bytes, StandardCharsets.ISO_8859_1);
    }

    private static int count(String text, String part) {
        int n = 0;
        for (int at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + part.length())) {
            n++;
        }
        return n;
    }

    private static Path sleepwords(Path root) {
        return root.resolve("conf").resolve("server").resolve("data").resolve("sleepwords");
    }

    /**
     * A data root under {@code dir}: the shared one's entries linked, down to {@code conf/server/data}, which gains
     * the two directories of images. Each image is 255 by 40, black, with its odd rows white up to the given column.
     */
    private static Path dataRoot(Path dir, Map<String, Integer> ordinary, Map<String, Integer> special) throws IOException {
        Path shared = ContentLiveWorld.dataRoot();
        Path root = dir.resolve("dataroot");
        Path at = root;
        Path from = shared;
        for (String down : new String[] {"conf", "server", "data"}) {
            link(from, at, down);
            at = at.resolve(down);
            from = from.resolve(down);
        }
        link(from, at, "");
        images(at.resolve("sleepwords"), ordinary);
        images(at.resolve("specialsleepwords"), special);
        return root;
    }

    /** {@code to} made a directory holding a link to each entry of {@code from} but {@code except}. */
    private static void link(Path from, Path to, String except) throws IOException {
        Files.createDirectories(to);
        try (Stream<Path> entries = Files.list(from)) {
            for (Path entry : entries.toList()) {
                if (!entry.getFileName().toString().equals(except)) {
                    Files.createSymbolicLink(to.resolve(entry.getFileName()), entry.toRealPath());
                }
            }
        }
    }

    private static void images(Path dir, Map<String, Integer> images) throws IOException {
        if (images.isEmpty()) {
            return;
        }
        Files.createDirectories(dir);
        for (Map.Entry<String, Integer> e : images.entrySet()) {
            BufferedImage image = new BufferedImage(255, 40, BufferedImage.TYPE_INT_RGB);
            for (int y = 1; y < 40; y += 2) {
                for (int x = 0; x < e.getValue(); x++) {
                    image.setRGB(x, y, 0xFFFFFF);
                }
            }
            ImageIO.write(image, "png", dir.resolve(e.getKey()).toFile());
        }
    }
}
