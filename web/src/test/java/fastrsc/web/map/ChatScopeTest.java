package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.util.ArrayList;
import java.util.List;
import fastrsc.server.staff.StaffRules;
import java.util.Set;
import openrsc.livemap.stream.Viewer;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The chat each kind of viewer is sent, live and as history: an anonymous one none; a login only what one of its own
 * characters' game clients was sent (the feed names them: {@link WorldWire.Chat#heard}) and every line they sent; a
 * staff member every line its group reads ({@link StaffScope}: others' private lines from an Admin up), and every line
 * of its own characters, each one in none of their characters' chat marked distant; no public line of invisible staff
 * of a senior group. A feed that names no one has
 * them estimated: a public line to every player in range ({@link FeedWorld#HEARING_TILES}, on its floor), a private
 * one to its recipient.
 */
class ChatScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO =
            "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                    + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";

    /**
     * Around Alpha: Bravo 11 and 11 tiles off (242, 15.56 cut to 15: in range), Carol 12 and 12 (288, out), Dave a
     * floor up, Erin 15 east.
     */
    private static final String PLAYERS = "\"players\":{\"u\":["
            + player(1, 200, 650, "Alpha") + "," + player(2, 211, 661, "Bravo") + "," + player(3, 212, 662, "Carol")
            + "," + player(4, 200, 650 + 944, "Dave") + "," + player(5, 215, 650, "Erin_X") + "]}";

    /**
     * Lines as the server sent them, each with the keys of the players it went to. Alpha (1) blocks public chat from
     * Bravo though Bravo stands in range, reads global chat but not Dave's (ignored), and is in Bravo's clan.
     */
    private static final String SENT = "\"chat\":["
            + line("public", "Bravo", 2, null, "near", "1,2,5") + ","
            + line("public", "Bravo", 2, null, "blocked", "2,5") + ","
            + line("public", "Dave", 4, null, "upstairs", "4") + ","
            + line("private", "Alpha", 1, "Carol", "mine", "3") + ","
            + line("private", "Carol", 3, "Alpha", "to me", "1") + ","
            + line("private", "Bravo", 2, "Carol", "psst", "3") + ","
            + line("private", "Bravo", 2, "Alpha", "refused", "") + ","
            + line("global", "Carol", 3, null, "everyone", "1,2,4,5") + ","
            + line("global", "Dave", 4, null, "ignored", "2,3") + ","
            + line("clan", "Bravo", 2, "Lobsters", "clan meet", "1,2") + ","
            + line("clan", "Carol", 3, "Crabs", "other clan", "3") + ","
            + line("public", "Alpha", 1, null, "me", "1,2,5") + "]";

    private static final List<String> EVERY_LINE = List.of(
            "near",
            "blocked",
            "upstairs",
            "mine",
            "to me",
            "psst",
            "refused",
            "everyone",
            "ignored",
            "clan meet",
            "other clan",
            "me");
    private static final List<String> ALPHAS = List.of("near", "mine", "to me", "everyone", "clan meet", "me");
    private static final List<String> MARKED_FOR_ALPHA = List.of(
            "near",
            "blocked*",
            "upstairs*",
            "mine",
            "to me",
            "psst*",
            "refused*",
            "everyone",
            "ignored*",
            "clan meet",
            "other clan*",
            "me");

    /** The same lines from a feed that does not say whom each went to. */
    private static final String UNSAID = SENT.replaceAll(",\"h\":\\[[0-9,]*\\]", "");

    private static String player(int key, int x, int z, String name) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"look\""
                + ",null,null,null,null,null,null,null,null,10]";
    }

    private static String line(String kind, String from, int index, String to, String text, String heard) {
        return "{\"k\":\"" + kind + "\",\"f\":\"" + from + "\",\"i\":" + index
                + (to == null ? "" : ",\"t\":\"" + to + "\"") + ",\"m\":\"" + text + "\",\"h\":[" + heard + "]}";
    }

    private static final class Feed {
        final FeedWorld world = new FeedWorld(1);
        final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
        long tick;

        Feed() {
            hub.publish(world, world.apply(MAPPER.readTree(HELLO), 0));
            frame(",\"full\":true," + PLAYERS);
        }

        void frame(String body) {
            tick++;
            hub.publish(
                    world,
                    world.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":" + tick + body + "}}"), tick * 640));
        }
    }

    /** The texts of a chat event's or a history's lines, a distant one starred. */
    private static List<String> texts(JsonNode lines) {
        List<String> out = new ArrayList<>();
        for (JsonNode l : lines) {
            out.add(l.get("text").asString() + (l.get("distant").asBoolean() ? "*" : ""));
        }
        return out;
    }

    private static Viewer join(Feed f, String session, ViewScope scope) throws InterruptedException {
        Viewer v = new Viewer(session != null);
        f.hub.join(v.client, session, scope, WorldHub.FIRST);
        v.next("world");
        assertEquals(0, v.next("chat-history").get("lines").size());
        return v;
    }

    @Test
    void anAnonymousViewerIsSentNoChatLiveOrAsHistory() throws Exception {
        Feed f = new Feed();
        Viewer anon = join(f, null, ViewScope.PUBLIC);
        f.frame("," + SENT);
        for (String frame; (frame = anon.poll()) != null; ) {
            assertFalse(frame.contains("\"chat\""), "no chat: " + frame);
            for (String text : EVERY_LINE) {
                assertFalse(frame.contains("\"" + text + "\""), text);
            }
        }
        Viewer late = new Viewer(false);
        f.hub.join(late.client, null, WorldHub.FIRST);
        late.next("world");
        assertEquals(0, late.next("chat-history").get("lines").size());
    }

    @Test
    void aLoginIsSentOnlyWhatItsOwnCharactersWereSentAndWhatTheySaid() throws Exception {
        Feed f = new Feed();
        Viewer owner = join(f, "owner", ViewScope.owner(ViewScope.PUBLIC, Set.of("alpha")));
        f.frame("," + SENT);
        owner.next("world");
        JsonNode chat = owner.next("chat");
        assertEquals(ALPHAS, texts(chat.get("lines")));
        Viewer late = new Viewer(true);
        f.hub.join(late.client, "late", ViewScope.owner(ViewScope.PUBLIC, Set.of("ALPHA")), WorldHub.FIRST);
        late.next("world");
        assertEquals(ALPHAS, texts(late.next("chat-history").get("lines")), "the same as its history");

        Viewer erin = new Viewer(true);
        f.hub.join(erin.client, "erin", ViewScope.owner(ViewScope.PUBLIC, Set.of("Erin X")), WorldHub.FIRST);
        erin.next("world");
        assertEquals(
                List.of("near", "blocked", "everyone", "me"),
                texts(erin.next("chat-history").get("lines")),
                "a name folded as the game folds it");
    }

    /** A login that is not staff's, in its own audience ({@link WorldHub#joinOwner}), hears as an owner does. */
    @Test
    void anOwnersSessionHearsWhatItsCharactersWereSent() throws Exception {
        Feed f = new Feed();
        Viewer owner = new Viewer(true);
        f.hub.joinOwner(owner.client, "owner", Set.of("alpha"), WorldHub.FIRST);
        owner.next("world");
        assertEquals(0, owner.next("chat-history").get("lines").size());
        f.frame("," + SENT);
        owner.next("world");
        assertEquals(ALPHAS, texts(owner.next("chat").get("lines")));
    }

    @Test
    void aFeedThatNamesNoOneHasTheLinesEstimated() throws Exception {
        Feed f = new Feed();
        Viewer staff = join(f, "staff", ViewScope.staff(ViewScope.EVERYTHING, Set.of("Alpha")));
        f.frame("," + UNSAID);
        staff.next("world");
        assertEquals(
                List.of(
                        "near",
                        "blocked",
                        "upstairs*",
                        "mine",
                        "to me",
                        "psst*",
                        "refused",
                        "everyone*",
                        "ignored*",
                        "clan meet*",
                        "other clan*",
                        "me"),
                texts(staff.next("chat").get("lines")),
                "public lines in range, private ones to their recipient, global and clan ones to no one");
        Viewer carol = new Viewer(true);
        f.hub.join(carol.client, "carol", ViewScope.owner(ViewScope.PUBLIC, Set.of("carol")), WorldHub.FIRST);
        carol.next("world");
        assertEquals(
                List.of("near", "blocked", "mine", "to me", "psst", "everyone", "other clan"),
                texts(carol.next("chat-history").get("lines")),
                "Bravo's lines from a tile off, Alpha's from 12 and 12 off not");
    }

    @Test
    void aStaffMemberIsSentEveryLineThoseInNoneOfTheirCharactersChatMarked() throws Exception {
        Feed f = new Feed();
        Viewer staff = join(f, "staff", ViewScope.staff(ViewScope.EVERYTHING, Set.of("Alpha")));
        Viewer away = join(f, "away", ViewScope.staff(ViewScope.EVERYTHING, Set.of()));
        f.frame("," + SENT);
        staff.next("world");
        assertEquals(MARKED_FOR_ALPHA, texts(staff.next("chat").get("lines")));
        away.next("world");
        assertEquals(
                EVERY_LINE.stream().map(t -> t + "*").toList(),
                texts(away.next("chat").get("lines")),
                "a staff member with no character in the world: every line distant");
        Viewer late = new Viewer(true);
        f.hub.join(late.client, "late", ViewScope.staff(ViewScope.EVERYTHING, Set.of("alpha")), WorldHub.FIRST);
        late.next("world");
        assertEquals(MARKED_FOR_ALPHA, texts(late.next("chat-history").get("lines")));
    }

    /** A staff member of {@code group}, reading as upstream's split lets it, owning {@code own}. */
    private static ViewScope staffOf(int group, String... own) {
        return ViewScope.staff(StaffScope.of(group, FakeSessions.reads(group)), Set.of(own));
    }

    @Test
    void onlyAnAdminUpReadsOthersPrivateLinesAndEachReadsTheirOwnCharacters() throws Exception {
        Feed f = new Feed();
        Viewer pmod = join(f, "pmod", staffOf(StaffRules.PLAYER_MOD, "Alpha"));
        Viewer mod = join(f, "mod", staffOf(StaffRules.MOD, "Alpha"));
        Viewer admin = join(f, "admin", staffOf(StaffRules.ADMIN, "Alpha"));
        Viewer owner = join(f, "owner", staffOf(StaffRules.OWNER, "Alpha"));
        f.frame("," + SENT);
        List<String> ownPms =
                MARKED_FOR_ALPHA.stream().filter(t -> !t.equals("psst*") && !t.equals("refused*")).toList();
        for (Viewer v : List.of(pmod, mod)) {
            v.next("world");
            assertEquals(ownPms, texts(v.next("chat").get("lines")), "Alpha's private lines, no one else's");
        }
        for (Viewer v : List.of(admin, owner)) {
            v.next("world");
            assertEquals(MARKED_FOR_ALPHA, texts(v.next("chat").get("lines")));
        }
        Viewer late = new Viewer(true);
        f.hub.join(late.client, "late", staffOf(StaffRules.PLAYER_MOD, "alpha"), WorldHub.FIRST);
        late.next("world");
        assertEquals(ownPms, texts(late.next("chat-history").get("lines")), "the same as its history");
        Viewer away = new Viewer(true);
        f.hub.join(away.client, "away", staffOf(StaffRules.MOD), WorldHub.FIRST);
        away.next("world");
        assertEquals(
                EVERY_LINE.stream()
                        .filter(t -> !List.of("mine", "to me", "psst", "refused").contains(t))
                        .map(t -> t + "*")
                        .toList(),
                texts(away.next("chat-history").get("lines")),
                "no character of its own: no private line at all");
    }

    @Test
    void anInvisibleStaffMembersPublicLinesReachNoJuniorGroup() throws Exception {
        Feed f = new Feed();
        // Ghost, an invisible Admin (flags 4, group 1), beside Alpha.
        String ghost = "[6,0,201,650,\"Ghost\",2,null,10,10,3,\"look\",null,null,null,null,null,null,null,4,1]";
        f.frame(",\"players\":{\"u\":[" + ghost + "]}");
        Viewer mod = join(f, "mod", staffOf(StaffRules.SUPER_MOD));
        Viewer admin = join(f, "admin", staffOf(StaffRules.ADMIN));
        Viewer owner = join(f, "owner", staffOf(StaffRules.OWNER));
        f.frame(",\"chat\":[" + line("public", "Ghost", 6, null, "boo", "1,6") + ","
                + line("global", "Ghost", 6, null, "to all", "1,2,3,4,5,6") + ","
                + line("public", "Bravo", 2, null, "hi", "1,2,5") + "]");
        mod.next("world");
        assertEquals(List.of("to all*", "hi*"), texts(mod.next("chat").get("lines")), "global chat reaches everyone");
        for (Viewer v : List.of(admin, owner)) {
            v.next("world");
            assertEquals(List.of("boo*", "to all*", "hi*"), texts(v.next("chat").get("lines")));
        }
        // Bravo says a line and logs out in one tick: who said it cannot be told, and only the Owner hears it.
        f.frame(",\"players\":{\"r\":[2]},\"chat\":[" + line("public", "Bravo", 2, null, "bye", "1,5") + "]");
        for (Viewer v : List.of(mod, admin)) {
            v.next("world");
        }
        owner.next("world");
        assertEquals(List.of("bye*"), texts(owner.next("chat").get("lines")));
        for (Viewer v : List.of(mod, admin)) {
            for (String frame; (frame = v.poll()) != null; ) {
                assertFalse(frame.contains("\"bye\""), frame);
            }
        }
    }

    /** Viewers of one audience who hear the same lines share a frame; a frame of no line is the audience's own. */
    @Test
    void viewersHearingAlikeShareAFrame() throws Exception {
        Feed f = new Feed();
        Viewer anon = join(f, null, ViewScope.PUBLIC);
        Viewer owner = join(f, "owner", ViewScope.owner(ViewScope.PUBLIC, Set.of("Carol")));
        Viewer a = join(f, "a", ViewScope.staff(ViewScope.EVERYTHING, Set.of("Alpha")));
        Viewer b = join(f, "b", ViewScope.staff(ViewScope.EVERYTHING, Set.of("alpha")));
        Viewer c = join(f, "c", ViewScope.staff(ViewScope.EVERYTHING, Set.of("Carol")));
        f.frame(",\"players\":{\"p\":[[1,2,201]]}");
        f.frame(",\"players\":{\"p\":[[1,2,202]]}," + SENT);
        for (Viewer v : List.of(anon, owner, a, b, c)) {
            while (v.poll() != null) {
                // every frame sent so far, which the socket sends on a thread of its own
            }
            v.binary.clear();
        }
        f.frame(",\"players\":{\"p\":[[1,2,203]]}");
        assertArrayEquals(anon.binary.take(), owner.binary.take(), "no line: the public frame");
        byte[] fromA = a.binary.take();
        assertArrayEquals(fromA, b.binary.take());
        assertArrayEquals(fromA, c.binary.take());
        f.frame(",\"players\":{\"p\":[[1,2,204]]}," + SENT);
        byte[] withA = a.binary.take();
        assertArrayEquals(withA, b.binary.take(), "one character, its name folded alike");
        assertFalse(java.util.Arrays.equals(withA, c.binary.take()), "another's marks");
        assertFalse(java.util.Arrays.equals(anon.binary.take(), owner.binary.take()), "the lines Carol heard");
    }
}
