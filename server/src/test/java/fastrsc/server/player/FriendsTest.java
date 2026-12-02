package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;

/** The private message and friend status decisions, the backbone of one world, and the chat cipher both ways. */
class FriendsTest {

    /** A peer with fixed settings and lists. */
    private record Stub(long usernameHash, int blockPrivate, Set<Long> friends, Set<Long> ignored, boolean isMod) implements Peer {
        @Override
        public String username() {
            return "stub";
        }

        @Override
        public String formerName() {
            return "";
        }

        @Override
        public boolean friendsWith(long h) {
            return friends.contains(h);
        }

        @Override
        public boolean ignoring(long h) {
            return ignored.contains(h);
        }

        @Override
        public boolean hasElevatedPrivileges() {
            return isMod;
        }

        @Override
        public int icon() {
            return 0;
        }

        @Override
        public int index() {
            return 0;
        }
    }

    private static Player player(String name, int group) {
        Player p = new Player(name, name.hashCode(), 18, 14);
        p.groupId = group;
        return p;
    }

    @Test
    void a_message_needs_the_recipient_on_the_senders_list() {
        Player alice = player("alice", 10);
        Stub bob = new Stub(2, 0, Set.of(), Set.of(), false);
        assertEquals(Friends.Delivery.NOT_A_FRIEND, Friends.delivery(alice, bob));
        alice.friends.put(2L, "bob");
        assertEquals(Friends.Delivery.DELIVERED, Friends.delivery(alice, bob));
    }

    @Test
    void non_friends_blocking_lets_only_friends_through_and_all_blocks_everyone_but_a_mod() {
        Player alice = player("alice", 10);
        alice.friends.put(2L, "bob");
        long a = alice.usernameHash;
        assertEquals(Friends.Delivery.BLOCKED, Friends.delivery(alice, new Stub(2, 1, Set.of(), Set.of(), false)));
        assertEquals(Friends.Delivery.DELIVERED, Friends.delivery(alice, new Stub(2, 1, Set.of(a), Set.of(), false)));
        assertEquals(Friends.Delivery.BLOCKED, Friends.delivery(alice, new Stub(2, 2, Set.of(a), Set.of(), false)));
        assertEquals(Friends.Delivery.BLOCKED, Friends.delivery(alice, new Stub(2, 0, Set.of(a), Set.of(a), false)));
        Player mod = player("mod", 2);
        mod.friends.put(2L, "bob");
        assertEquals(Friends.Delivery.DELIVERED, Friends.delivery(mod, new Stub(2, 2, Set.of(), Set.of(mod.usernameHash), false)));
    }

    @Test
    void a_friend_shows_online_unless_it_hides_from_the_viewer() {
        Player viewer = player("viewer", 10);
        long v = viewer.usernameHash;
        assertEquals(6, Friends.onlineStatus(viewer, new Stub(2, 0, Set.of(), Set.of(), false)));
        assertEquals(0, Friends.onlineStatus(viewer, new Stub(2, 1, Set.of(), Set.of(), false)));
        assertEquals(6, Friends.onlineStatus(viewer, new Stub(2, 1, Set.of(v), Set.of(), false)));
        assertEquals(0, Friends.onlineStatus(viewer, new Stub(2, 2, Set.of(v), Set.of(), false)));
        assertEquals(6, Friends.onlineStatus(player("mod", 2), new Stub(2, 2, Set.of(), Set.of(), false)));
    }

    @Test
    void a_login_is_heard_by_its_friends_as_its_privacy_allows() {
        Player other = player("other", 10);
        Stub in = new Stub(2, 1, Set.of(other.usernameHash), Set.of(), false);
        assertFalse(Friends.alerted(other, in));
        other.friends.put(2L, "in");
        assertTrue(Friends.alerted(other, in));
        assertFalse(Friends.alerted(other, new Stub(2, 1, Set.of(), Set.of(), false)));
        assertFalse(Friends.alerted(other, new Stub(2, 2, Set.of(other.usernameHash), Set.of(), false)));
    }

    @Test
    void the_backbone_finds_accounts_ignoring_case_and_counts_private_messages() {
        LocalBackbone b = new LocalBackbone(List.of(new Backbone.Account("Bob Smith", "", 10)), h -> null);
        assertEquals("Bob Smith", b.account("bob smith").username());
        assertNull(b.account("bob_smith"));
        b.put(new Backbone.Account("Bob Smith", "", 2));
        assertEquals(2, b.account("BOB SMITH").groupId());
        assertEquals(1, b.nextPrivateMessage());
        assertEquals(2, b.nextPrivateMessage());
    }

    @Test
    void the_backbone_hands_a_notice_to_one_player_or_to_everyone() {
        List<String> seen = new ArrayList<>();
        LocalBackbone b = new LocalBackbone(List.of(), h -> null);
        b.receiver(new Notice.Receiver() {
            @Override
            public void everyone(Notice n) {
                seen.add("all " + n);
            }

            @Override
            public void one(long to, Notice n) {
                seen.add(to + " " + n);
            }
        });
        b.publish(new Notice.LoggedIn(5));
        b.send(7, new Notice.FriendUpdate(5, "a", ""));
        assertEquals(List.of("all LoggedIn[usernameHash=5]", "7 FriendUpdate[about=5, name=a, formerName=]"), seen);
    }

    /**
     * The lists' limits are the client's (FriendHandler.java:23-34): friends the lower of its {@code maxFriends} and 200 on
     * a members' world, ignores its {@code maxIgnore}. Every client starts at 50 and 50, takes 100 friends from 97, 200
     * from 196 and 100 ignores from 200 (ClientLimitations.java:32-33, :171-174, :200-205); a custom client is past them
     * all. A list at its limit refuses the next name with its line (FriendHandler.java:46-50, :117-121); one short of it
     * takes it. Runs only with {@code -Dfastrsc.dataRoot}.
     */
    @Test
    void each_client_keeps_its_own_friend_and_ignore_limits() throws Exception {
        fastrsc.server.model.GameWorld world = fastrsc.server.TestWorld.of("uranium.conf", java.util.Map.of("want_global_friend", "false"));
        assertTrue(world.config.game().memberWorld());
        Friends friends = new Friends(world, new fastrsc.server.login.WorldEntry(world, null));
        friends.wire(new LocalBackbone(List.of(new Backbone.Account("Newcomer", "", 10)), h -> null), List::of, false);
        int[][] limits = {{38, 50, 50}, {69, 50, 50}, {115, 100, 50}, {177, 100, 50}, {196, 200, 50}, {198, 200, 50}, {199, 200, 50},
            {200, 200, 100}, {203, 200, 100}, {235, 200, 100}, {10010, 200, 100}};
        for (int[] l : limits) {
            int version = l[0];
            Player full = listed(version, l[1], l[2]);
            friends.handle(full, fastrsc.server.protocol.Inbound.Op.SOCIAL_ADD_FRIEND, "Newcomer");
            friends.handle(full, fastrsc.server.protocol.Inbound.Op.SOCIAL_ADD_IGNORE, "Newcomer");
            String told = new String(full.out.take(), java.nio.charset.StandardCharsets.ISO_8859_1);
            assertEquals(l[1], full.friends.size(), version + "'s friends");
            assertEquals(l[2], full.ignores.size(), version + "'s ignores");
            assertTrue(told.contains("Friend list is full") && told.contains("Ignore list full"), version + ": " + told);
            Player room = listed(version, l[1] - 1, l[2] - 1);
            friends.handle(room, fastrsc.server.protocol.Inbound.Op.SOCIAL_ADD_FRIEND, "Newcomer");
            friends.handle(room, fastrsc.server.protocol.Inbound.Op.SOCIAL_ADD_IGNORE, "Newcomer");
            assertEquals(l[1], room.friends.size(), version + " one short of its friends' limit");
            assertEquals(l[2], room.ignores.size(), version + " one short of its ignores' limit");
        }
    }

    /** A player of a client of {@code version} with {@code friends} friends and {@code ignores} names ignored. */
    private static Player listed(int version, int friends, int ignores) {
        Player p = player("lister", 10);
        p.profile = fastrsc.server.protocol.ClientProfile.of(version, fastrsc.server.protocol.ClientProfile.LoginLimits.NONE, false);
        for (int i = 0; i < friends; i++) {
            p.friends.put(1_000L + i, "friend " + i);
        }
        for (int i = 0; i < ignores; i++) {
            p.ignores.add(5_000L + i);
            p.ignoreFormerHashes.put(5_000L + i, 0L);
        }
        return p;
    }

    @Test
    void a_line_enciphers_to_what_the_client_sends() {
        byte[] recorded = {0x13, 0x06, (byte) 0xc3, 0x3f, 0x23, (byte) 0xd7, 0x28, 0x3d, 0x06, 0x77, (byte) 0xe4, (byte) 0xad, 0x00};
        String line = ChatCipher.decode(recorded);
        assertArrayEquals(recorded, ChatCipher.encode(line));
        String text = "Hello there, 123 @red@wide world!";
        assertEquals(text, ChatCipher.decode(ChatCipher.encode(text)));
    }

    @Test
    void a_long_line_takes_a_two_byte_count_and_an_unknown_character_is_a_question_mark() {
        String text = "x".repeat(200);
        byte[] enc = ChatCipher.encode(text);
        assertEquals((byte) 0x80, enc[0]);
        assertEquals((byte) 200, enc[1]);
        assertEquals(text, ChatCipher.decode(enc));
        assertEquals("a?b€", ChatCipher.decode(ChatCipher.encode("a一b€")));
    }
}
