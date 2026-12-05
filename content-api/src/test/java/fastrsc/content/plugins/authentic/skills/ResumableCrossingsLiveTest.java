package fastrsc.content.plugins.authentic.skills;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.content.ResumableCrossings;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.backbone.Database;
import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player saved part-way through a crossing with its record set logs in and the same crossing runs on from the recorded
 * step: its moves, lines, experience, damage and quest stage as upstream's uninterrupted script gives them, the record
 * cleared at its end. A record of no crossing is cleared and nothing happens; a player on one of these tiles with no
 * record is never moved. A deliberate deviation (design §2, D-resumable-crossings). On a live Cabbage world (the lava
 * stones are custom locations, {@code location_data: 2}), so tagged {@code cabbage}, over sockets, its tick at 40 ms;
 * needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class ResumableCrossingsLiveTest {

    private static final int USER = 10;
    private static final int LOGOUT = 102;
    private static final int SHILO_VILLAGE = 40;
    /** The custom client's first option on a scenery. */
    private static final int OP_LOC = 136;
    /** {@code UndergroundPassOrbs.SOUTH_WEST_PASSAGE}, at 740,3452. */
    private static final int SOUTH_WEST_PASSAGE = 815;
    private static final int HITS = 50;
    private static final Map<String, String> FAST = Map.of("game_tick", "40", "duration_tick", "640");

    @TempDir
    static Path dir;

    private static ContentLiveWorld live;

    private static int logins;

    /**
     * The characters whose crossing starts or ends among aggressive NPCs, each of which sets on a player of these
     * characters' combat level that comes in range: the poison spiders by the King Black Dragon's lava stones, the
     * Wilderness ledge's skeletons, the white wolves and pack leaders where the glider lands on White Wolf Mountain,
     * the Undead Ones where the raft starts and where the fissure lands, the jogres and jungle spiders where the raft
     * lands, the giant bats by the trap grills. One could hold the player in a fight, poison it or kill it, which moves
     * it to where it respawns, before the test reads it: each is invulnerable from its first login ({@code
     * Player.isInvulnerableTo}, Player.java:3704-3713, which keeps an NPC from setting on it and changes nothing a
     * crossing does). The crash's player is not, as its crossing ends with the jogre's chase.
     */
    private static final Set<String> AMONG_AGGRESSIVE_NPCS =
            Set.of("todungeon", "tokbd", "stale", "walker", "ledge", "wolf", "raft", "fissure", "grill");

    @BeforeAll
    static void boot() throws Exception {
        String names = AMONG_AGGRESSIVE_NPCS.stream().map(n -> "'" + n + "'").collect(java.util.stream.Collectors.joining(", "));
        // The cache as a save writes it (CharacterRows: its keys by cache_keys id, type 2 a Boolean, its values as text).
        live = ContentLiveWorld.bootAfter(dir, "rsccabbage.conf", FAST, java.util.List.of(
                        "INSERT INTO cache_keys (name) VALUES ('invulnerable') ON CONFLICT (name) DO NOTHING",
                        "UPDATE characters c SET cache_key = ARRAY[(SELECT id FROM cache_keys WHERE name = 'invulnerable')],"
                                + " cache_type = ARRAY[2]::smallint[], cache_value = ARRAY['true'] FROM accounts a"
                                + " WHERE a.id = c.account_id AND lower(a.username) IN (" + names + ")"),
                character("todungeon", 276, 3015),
                character("tokbd", 276, 3015),
                character("ledge", 299, 111),
                character("karamja", 221, 3567),
                character("varrock", 221, 3567),
                character("alkharid", 221, 3567),
                character("wolf", 221, 3567),
                character("stronghold", 221, 3567),
                character("crash", 425, 764),
                character("raft", 357, 3673),
                character("fissure", 380, 3692),
                character("handholds", 380, 3692),
                character("bridge", 458, 836),
                character("grill", 711, 3464),
                character("passage", 742, 3453),
                character("roped", 742, 3453),
                character("stale", 276, 3015),
                character("offmap", 711, 3464),
                character("walker", 120, 648),
                character("passer", 120, 648),
                character("kicked", 120, 648));
        Database.Config db = live.database();
        try (java.sql.Connection c = java.sql.DriverManager.getConnection(db.url(), db.user(), db.password());
                java.sql.ResultSet rs = c.createStatement().executeQuery("SELECT count(*) FROM characters c JOIN accounts a"
                        + " ON a.id = c.account_id WHERE cardinality(c.cache_key) = 1 AND lower(a.username) IN (" + names + ")")) {
            rs.next();
            assertEquals(AMONG_AGGRESSIVE_NPCS.size(), rs.getInt(1), "each invulnerable as it is stored");
        }
    }

    private static ContentLiveWorld.Character character(String name, int x, int y) {
        return new ContentLiveWorld.Character(name, USER, x, y);
    }

    @AfterAll
    static void close() {
        if (live != null) {
            live.close();
        }
    }

    /**
     * The login from a loopback address of its own, so the world's login throttle per host ({@code shouldAllowLogin})
     * never refuses one login for the others'.
     */
    private static ContentLiveWorld.Client logIn(String name) throws Exception {
        logins++;
        return live.logInFrom(name, "127.0.2." + logins);
    }

    private static Player engine(fastrsc.server.model.GameWorld world, String name) {
        return world.onlinePlayer.apply(Logins.usernameToHash(name));
    }

    private static int[] at(String name) throws Exception {
        return live.of(name, p -> new int[] {p.x, p.y});
    }

    private static Object record(String name) throws Exception {
        return live.of(name, p -> p.cache.get(ResumableCrossings.KEY));
    }

    private static long agilityXp(String name) throws Exception {
        int agility = live.call(world -> world.skills.index("Agility"));
        return live.of(name, p -> p.xp[agility]);
    }

    private static int hits(String name) throws Exception {
        int hits = live.call(world -> world.skills.index("Hits"));
        return live.of(name, p -> p.level[hits]);
    }

    /** The content API's view of the logged-in player of that name, acted on on the game thread. */
    private static void act(String name, Consumer<fastrsc.content.api.model.entity.player.Player> work) throws Exception {
        live.content(w -> {
            work.accept(w.player(w.engine().onlinePlayer.apply(Logins.usernameToHash(name))));
            return true;
        });
    }

    /**
     * Logs the player out, asking again while the world refuses it (Player.java:818-829); one an NPC keeps in a fight, as
     * the jogre by the crashed glider can, is forced out as a shutdown forces it.
     */
    private static void logOut(String name, ContentLiveWorld.Client client) throws Exception {
        for (int i = 0; i < 20 && live.of(name, p -> p) != null; i++) {
            client.send(LOGOUT);
            live.ticks(2);
        }
        if (live.of(name, p -> p) != null) {
            live.call(world -> {
                engine(world, name).unregister(Player.Force.FORCED);
                return null;
            });
            ContentLiveWorld.waitFor(() -> live.of(name, p -> p) == null, name + " forced out");
        }
        assertNull(live.of(name, p -> p), name + " logged out");
        client.close();
    }

    /**
     * The player logged in where it was made, given {@value #HITS} hits, {@code record} and what {@code also} does, logged
     * out, and logged in again: the second login's client.
     */
    private static ContentLiveWorld.Client savedWith(String name, String record, Consumer<fastrsc.content.api.model.entity.player.Player> also)
            throws Exception {
        ContentLiveWorld.Client first = logIn(name);
        live.call(world -> {
            Player p = engine(world, name);
            int hits = world.skills.index("Hits");
            p.level[hits] = HITS;
            p.maxLevel[hits] = HITS;
            if (record != null) {
                p.cache.put(ResumableCrossings.KEY, record);
            }
            return null;
        });
        act(name, also);
        logOut(name, first);
        return logIn(name);
    }

    private static ContentLiveWorld.Client savedWith(String name, String record) throws Exception {
        return savedWith(name, record, p -> {});
    }

    /** The crossing run on until it lands on {@code end} with its record cleared; no plugin threw. */
    private static void runsOnTo(String name, ContentLiveWorld.Client client, int x, int y) throws Exception {
        ContentLiveWorld.waitFor(() -> {
            int[] here = at(name);
            assertNotNull(here, name + " in the world");
            return here[0] == x && here[1] == y && record(name) == null;
        }, name + " at " + x + "," + y + " with no record");
        live.ticks(4);
        assertArrayEquals(new int[] {x, y}, at(name), name + " stays where the crossing ends");
        assertFalse(live.log().contains("plugin threw"), live.log());
    }

    private static void said(ContentLiveWorld.Client client, String... lines) {
        for (String line : lines) {
            assertTrue(client.text().contains(line), line + " in " + client.text());
        }
    }

    @Test
    void theLavaTowardTheDungeonRunsOnFromItsMiddleStone() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("todungeon", "lava_to_dungeon:2")) {
            runsOnTo("todungeon", client, 272, 3012);
            said(client, "and skillfully cross the lava");
            assertTrue(agilityXp("todungeon") > 0, "the crossing's experience");
        }
    }

    @Test
    void theLavaTowardTheDragonRunsOnFromTheSameStone() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("tokbd", "lava_to_kbd:3")) {
            runsOnTo("tokbd", client, 281, 3015);
            said(client, "and skillfully cross the lava");
            assertTrue(agilityXp("tokbd") > 0, "the crossing's experience");
        }
    }

    @Test
    void theLedgeRunsOnToItsEndWithTheObstacleCounted() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("ledge", "wilderness_ledge:4")) {
            runsOnTo("ledge", client, 301, 111);
            assertTrue(agilityXp("ledge") > 0, "the ledge's experience");
            boolean[] counted = new boolean[1];
            act("ledge", p -> counted[0] = Set.of(708).equals(p.<Set<Integer>>getAttribute("obstaclesDone")));
            assertTrue(counted[0], "the ledge counted toward the course");
        }
    }

    /** One of the five flights whose last step lands it, from the gliders' shared holding tile. */
    private static void flies(String name, String record, int x, int y) throws Exception {
        try (ContentLiveWorld.Client client = savedWith(name, record)) {
            runsOnTo(name, client, x, y);
        }
    }

    @Test
    void theFlightToKaramjaLandsThere() throws Exception {
        flies("karamja", "glider_to_karamja:1", 389, 753);
    }

    @Test
    void theFlightToVarrockLandsThere() throws Exception {
        flies("varrock", "glider_to_varrock:1", 58, 504);
    }

    @Test
    void theFlightToAlKharidLandsThere() throws Exception {
        flies("alkharid", "glider_to_al_kharid:1", 88, 664);
    }

    @Test
    void theFlightToWhiteWolfMountainLandsThere() throws Exception {
        flies("wolf", "glider_to_white_wolf_mountain:1", 400, 461);
    }

    @Test
    void theFlightBackLandsAtTheStronghold() throws Exception {
        flies("stronghold", "glider_to_stronghold:1", 414, 2995);
    }

    @Test
    void theCrashRunsOnWithTheBrokenGlidersPilotFoundAgain() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("crash", "glider_crash_in_karamja:3")) {
            ContentLiveWorld.waitFor(() -> record("crash") == null, "the crash's record cleared");
            said(client, "you crash in south karamja");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void theRaftRunsOnPastTheWaterfallLeavingTheRaftLeftBehind() throws Exception {
        Point left = Point.location(357, 3673);
        try (ContentLiveWorld.Client client = savedWith("raft", "shilo_raft:7",
                p -> p.getWorld().registerGameObject(new GameObject(p.getWorld(), left, 698, 0, 0)))) {
            runsOnTo("raft", client, 341, 810);
            said(client, "...and plough through it!", "The raft soon breaks up.");
            Integer there = live.content(w -> {
                GameObject o = w.getRegionManager().getRegion(left).getGameObject(left);
                return o == null ? null : o.getID();
            });
            assertEquals(698, there, "the raft left at " + left + " stays, as upstream leaves it");
        }
    }

    /**
     * The fall's last line is said on its floor, among the Undead Ones, for some 50 ticks before the crossing ends: one that
     * set on the player could kill it first, and the crossing would end where it respawns ({@link #AMONG_AGGRESSIVE_NPCS}).
     */
    @Test
    void theFissureFallRunsOnToItsFloorAndMovesTheQuestOn() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("fissure", "shilo_fissure_fall:3",
                p -> p.updateQuestStage(SHILO_VILLAGE, 2))) {
            assertTrue(live.<Boolean>of("fissure", p -> p.cacheBool("invulnerable", false)), "invulnerable after the login");
            runsOnTo("fissure", client, 352, 3650);
            said(client, "Your body is battered as you hit the cavern walls.", "You hit the floor and it knocks the wind out of you!");
            assertTrue(hits("fissure") < HITS, "the fall's damage");
            assertTrue(agilityXp("fissure") > 0, "the fissure's experience");
            int[] stage = new int[1];
            act("fissure", p -> stage[0] = p.getQuestStage(SHILO_VILLAGE));
            assertEquals(3, stage[0], "the fissure's stage");
        }
    }

    @Test
    void theHandholdsFallFromTheSameTileRunsOnToTheTombFloor() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("handholds", "bervirius_handholds_fall:2",
                p -> p.updateQuestStage(SHILO_VILLAGE, 2))) {
            runsOnTo("handholds", client, 467, 3674);
            said(client, "And it knocks the wind out of you.");
            assertTrue(hits("handholds") < HITS, "the fall's damage");
            assertEquals(0, agilityXp("handholds"), "no experience");
            int[] stage = new int[1];
            act("handholds", p -> stage[0] = p.getQuestStage(SHILO_VILLAGE));
            assertEquals(2, stage[0], "the quest where it was");
        }
    }

    @Test
    void theBridgeFallRunsOnToTheRiverBank() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("bridge", "shilo_bridge_fall:3")) {
            runsOnTo("bridge", client, 459, 841);
            said(client, "You just manage to drag your pitiful frame onto the river bank.", "Though you nearly drowned in the river!");
            assertTrue(hits("bridge") < HITS, "the river's damage");
        }
    }

    @Test
    void theGrillTrapRunsOnOutOfThePit() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("grill", "underground_pass_grill_trap:2:684,3447")) {
            runsOnTo("grill", client, 679, 3448);
            said(client, "you fall onto a pit of spikes", "you crawl out of the pit", "and off the metal grill");
            assertTrue(hits("grill") < HITS, "the spikes' damage");
        }
    }

    @Test
    void thePassageWithoutTheRopeSwingsDownOntoTheSpikes() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("passage", "underground_pass_swinging_passage:2")) {
            runsOnTo("passage", client, 709, 3472);
            said(client, "the floor seems unstable", "throwing you onto a pit of spikes");
            assertTrue(hits("passage") < HITS, "the spikes' damage");
        }
    }

    @Test
    void thePassageWithTheRopeTiedLowersThePlayerToTheRopesFoot() throws Exception {
        try (ContentLiveWorld.Client client = savedWith("roped", "underground_pass_swinging_passage:3",
                p -> p.getCache().store("stalagmite", true))) {
            runsOnTo("roped", client, 716, 3481);
            said(client, "your rope saves you, slowly you lower yourself to the floor");
            assertEquals(HITS, hits("roped"), "no damage");
        }
    }

    @Test
    void aRecordOfNoCrossingIsClearedAndNothingHappens() throws Exception {
        try (var _ = savedWith("stale", "lava_to_dungeon:9")) {
            live.ticks(10);
            assertArrayEquals(new int[] {276, 3015}, at("stale"), "not moved");
            assertNull(record("stale"), "the record cleared");
            assertTrue(live.log().contains("crossing: stale's record lava_to_dungeon:9 resumes nothing: cleared"), live.log());
        }
    }

    @Test
    void aGrillTrapRecordOfNoTrapGrillsTileIsClearedAndNothingHappens() throws Exception {
        try (var _ = savedWith("offmap", "underground_pass_grill_trap:2:99999,99999")) {
            live.ticks(10);
            assertArrayEquals(new int[] {711, 3464}, at("offmap"), "not moved");
            assertNull(record("offmap"), "the record cleared");
            assertTrue(live.log().contains("crossing: offmap's record underground_pass_grill_trap:2:99999,99999 resumes nothing: cleared"),
                    live.log());
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void aPlayerOnACrossingsTileWithNoRecordIsNeverMoved() throws Exception {
        ContentLiveWorld.Client client = logIn("walker");
        act("walker", p -> p.teleport(276, 3015));
        live.ticks(6);
        assertArrayEquals(new int[] {276, 3015}, at("walker"), "not moved in play");
        logOut("walker", client);
        try (var _ = logIn("walker")) {
            live.ticks(10);
            assertArrayEquals(new int[] {276, 3015}, at("walker"), "not moved at the login");
            assertEquals(0, agilityXp("walker"), "given nothing");
        }
    }

    /** The player beside the south-west passage, which it clicks. */
    private static void clicksThePassage(String name, ContentLiveWorld.Client client) throws Exception {
        assertNotNull(live.besideTile(name, 740, 3452), "a free tile near the passage");
        live.ticks(3);
        client.send(OP_LOC, ByteBuffer.allocate(4).putShort((short) 740).putShort((short) 3452).array());
    }

    @Test
    void aCrossingRunToItsEndInPlayLeavesNoRecord() throws Exception {
        try (ContentLiveWorld.Client client = logIn("passer")) {
            clicksThePassage("passer", client);
            ContentLiveWorld.waitFor(() -> record("passer") != null, "the passage's record");
            runsOnTo("passer", client, 709, 3472);
            ContentLiveWorld.waitFor(() -> Boolean.FALSE.equals(live.of("passer", p -> p.busy)), "the crossing's last line said");
            assertNull(record("passer"), "no record once the crossing is over");
        }
    }

    @Test
    void aPlayerForcedOutPartWayIsSavedWithTheRecordAndRunsOnAtTheNextLogin() throws Exception {
        ContentLiveWorld.Client client = logIn("kicked");
        clicksThePassage("kicked", client);
        // Forced out before its last step, at least three ticks off, so that step's lines go to the next login.
        ContentLiveWorld.waitFor(() -> record("kicked") instanceof String r && !r.endsWith(":3"), "the passage under way");
        live.call(world -> {
            engine(world, "kicked").unregister(Player.Force.FORCED);
            return null;
        });
        ContentLiveWorld.waitFor(() -> live.of("kicked", p -> p) == null, "kicked out");
        client.close();
        try (ContentLiveWorld.Client again = logIn("kicked")) {
            runsOnTo("kicked", again, 709, 3472);
            said(again, "throwing you onto a pit of spikes");
        }
    }
}
