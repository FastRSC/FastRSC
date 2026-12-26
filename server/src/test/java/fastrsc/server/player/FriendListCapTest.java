package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Generator;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

/**
 * A client is sent no more friends or ignores than its family's lists hold, the rest kept stored, and nothing about a
 * name it was not sent: a deliberate deviation (design §2, U259). Each player's client is modelled as its packet
 * handlers keep the lists, and throws past their lengths as the client does. Needs {@code -Dfastrsc.dataRoot}.
 */
class FriendListCapTest {

    /** The versions of every family's list lengths: 50 and 50, 100 and 50, 200 and 50, 200 and 100, and the custom client. */
    private static final int[] VERSIONS = {38, 69, 115, 177, 196, 199, 203, 235, 10010};

    /**
     * A client of {@code profile}'s family as its handlers keep the lists, as its generator: a whole friend list in place
     * of its own where it takes one, else each update kept, a name it lacks added at the end unless the update is a
     * rename it applies itself; an ignore list in place of its own, a rename applied to the old name it holds.
     */
    private static final class Client implements Generator {
        final ClientProfile profile;
        final List<Long> friends = new ArrayList<>();
        final List<Long> ignores = new ArrayList<>();
        final List<Outbound> sent = new ArrayList<>();

        Client(ClientProfile profile) {
            this.profile = profile;
        }

        @Override
        public int opcode(Outbound p) {
            return p.opcode();
        }

        @Override
        public boolean write(Outbound p, Outbox o) {
            return false;
        }

        @Override
        public void send(Outbound p, Outbox o) {
            sent.add(p);
            switch (p) {
                case Outbound.FriendList l -> {
                    if (profile.friendListWhole()) {
                        friends.clear();
                    }
                    l.friends().forEach(this::update);
                }
                case Outbound.FriendUpdate u -> update(u);
                case Outbound.IgnoreList l -> {
                    ignores.clear();
                    for (String name : l.names()) {
                        add(ignores, hash(name), profile.maxIgnore());
                    }
                }
                case Outbound.IgnoreRenamed r -> {
                    int i = ignores.indexOf(hash(r.formerName()));
                    if (profile.friendRenames() && i >= 0) {
                        ignores.set(i, hash(r.name()));
                    }
                }
                default -> { }
            }
        }

        private void update(Outbound.FriendUpdate u) {
            boolean rename = profile.friendRenames() && (u.onlineStatus() & 1) != 0;
            int i = friends.indexOf(hash(rename ? u.formerName() : u.name()));
            if (i >= 0) {
                friends.set(i, hash(u.name()));
            } else if (!rename) {
                add(friends, hash(u.name()), profile.maxFriends());
            }
        }

        private static void add(List<Long> list, long hash, int length) {
            if (list.size() >= length) {
                throw new AssertionError("the client's list of " + length + " is written past");
            }
            list.add(hash);
        }

        /** The packets sent since the last call, of {@code type}. */
        <T extends Outbound> List<T> taken(Class<T> type) {
            List<T> out = sent.stream().filter(type::isInstance).map(type::cast).toList();
            sent.clear();
            return out;
        }
    }

    private static long hash(String name) {
        return Logins.usernameToHash(name);
    }

    private static String friendName(int i) {
        return "friend" + i;
    }

    private static String ignoreName(int i) {
        return "ignored" + i;
    }

    /** One world's socials with one player online, whose client is modelled. */
    private static final class Setup {
        final GameWorld world;
        final LocalBackbone backbone;
        final Friends friends;
        final Player player;
        final Client client;

        Setup(int version, int friendCount, int ignoreCount) throws Exception {
            world = fastrsc.server.TestWorld.of("uranium.conf", Map.of("want_global_friend", "false"));
            friends = new Friends(world, new WorldEntry(world, null));
            backbone = new LocalBackbone(List.of(), h -> null);
            player = new Player("lister", hash("lister"), 18, 14);
            player.groupId = 10;
            player.index = 1;
            player.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
            player.clientVersion = version;
            client = new Client(player.profile);
            player.out.plain(Codecs.Framing.CUSTOM, client);
            for (int i = 0; i < friendCount; i++) {
                player.friends.put(hash(friendName(i)), friendName(i));
                player.friendFormerNames.put(hash(friendName(i)), "");
            }
            for (int i = 0; i < ignoreCount; i++) {
                player.ignores.add(hash(ignoreName(i)));
                player.ignoreFormerHashes.put(hash(ignoreName(i)), 0L);
            }
            friends.wire(backbone, () -> List.of(player), false);
            backbone.receiver(friends);
            friends.entered(player);
            friends.sendLoginLists(player);
        }

        /** The first {@code n} stored friends, in the stored order. */
        List<Long> firstFriends(int n) {
            return player.friends.keySet().stream().limit(n).toList();
        }

        void holdsWhatTheServerSays() {
            assertTrue(client.friends.size() <= player.profile.maxFriends(), "friends within the client's list");
            assertTrue(client.ignores.size() <= player.profile.maxIgnore(), "ignores within the client's list");
            assertEquals(player.shownFriends, new TreeSet<>(client.friends), "the friends the client holds");
            assertEquals(player.shownFriends.size(), client.friends.size(), "no friend twice");
        }
    }

    @Test
    void a_long_list_logs_in_as_each_client_holds_it() throws Exception {
        for (int version : VERSIONS) {
            Setup s = new Setup(version, 200, 150);
            int friends = s.player.profile.maxFriends();
            int ignores = s.player.profile.maxIgnore();
            assertEquals(s.firstFriends(friends), s.client.friends, version + ": the first friends in the stored order");
            assertEquals(s.player.ignores.subList(0, ignores), s.client.ignores, version + ": the first ignores");
            assertEquals(200, s.player.friends.size(), version + ": every friend stays stored");
            assertEquals(150, s.player.ignores.size(), version + ": every ignore stays stored");
            assertTrue(s.player.ignores.contains(hash(ignoreName(149))), version + ": an ignore not sent still ignores");
            s.holdsWhatTheServerSays();
        }
    }

    @Test
    void lists_under_the_cap_are_sent_whole_and_updated_as_before() throws Exception {
        for (int version : VERSIONS) {
            ClientProfile profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
            int friends = profile.maxFriends() - 1;
            Setup s = new Setup(version, friends, profile.maxIgnore() - 1);
            assertEquals(s.firstFriends(friends), s.client.friends, version + ": every friend");
            assertEquals(s.player.ignores, s.client.ignores, version + ": every ignore");
            List<Outbound.FriendList> lists = s.client.taken(Outbound.FriendList.class);
            assertEquals(1, lists.size());
            assertEquals(friends, lists.getFirst().friends().size());
            for (int i = 0; i < friends; i += 17) {
                s.friends.everyone(new Notice.LoggedOut(hash(friendName(i)), friendName(i), ""));
                assertEquals(1, s.client.taken(Outbound.FriendUpdate.class).size(), version + ": the update of a friend held");
            }
            s.backbone.put(new Backbone.Account("Newcomer", "", 10));
            s.friends.handle(s.player, Inbound.Op.SOCIAL_ADD_FRIEND, "Newcomer");
            assertTrue(s.client.friends.contains(hash("Newcomer")), version + ": a friend added fills the list");
            s.holdsWhatTheServerSays();
        }
    }

    @Test
    void no_update_is_sent_about_a_friend_the_client_lacks() throws Exception {
        for (int version : new int[] {38, 177, 10010}) {
            Setup s = new Setup(version, 210, 0);
            s.client.taken(Outbound.class);
            long hidden = s.player.friends.lastKey();
            String name = s.player.friends.get(hidden);
            assertFalse(s.client.friends.contains(hidden));
            s.friends.everyone(new Notice.LoggedOut(hidden, name, ""));
            s.friends.everyone(new Notice.PrivateBlockChanged(hidden, name, "", 7));
            assertEquals(List.of(), s.client.taken(Outbound.FriendUpdate.class), version + ": nothing about a friend not held");
            long held = s.player.friends.firstKey();
            s.friends.everyone(new Notice.LoggedOut(held, s.player.friends.get(held), ""));
            assertEquals(1, s.client.taken(Outbound.FriendUpdate.class).size(), version + ": a friend held is updated");
            s.holdsWhatTheServerSays();
        }
    }

    @Test
    void a_remove_makes_room_for_the_first_stored_friend_the_client_lacks() throws Exception {
        for (int version : new int[] {38, 177, 235, 10010}) {
            Setup s = new Setup(version, 210, 0);
            int length = s.player.profile.maxFriends();
            long next = s.firstFriends(length + 1).getLast();
            long gone = s.client.friends.get(3);
            s.client.taken(Outbound.class);
            s.client.friends.remove(Long.valueOf(gone));
            s.friends.handle(s.player, Inbound.Op.SOCIAL_REMOVE_FRIEND, s.player.friends.get(gone));
            assertEquals(length, s.client.friends.size(), version + ": the room is filled");
            assertTrue(s.client.friends.contains(next), version + ": by the first stored friend it lacked");
            List<Outbound> sent = s.client.taken(Outbound.class);
            Class<?> expected = s.player.profile.friendListWhole() ? Outbound.FriendList.class : Outbound.FriendUpdate.class;
            assertEquals(1, sent.size(), version + ": one packet");
            assertTrue(expected.isInstance(sent.getFirst()), version + ": " + sent);
            s.holdsWhatTheServerSays();
        }
    }

    @Test
    void a_rename_is_sent_only_for_a_friend_the_client_holds() throws Exception {
        for (int version : new int[] {38, 177, 235, 10010}) {
            Setup s = new Setup(version, 210, 0);
            s.client.taken(Outbound.class);
            long hidden = s.player.friends.lastKey();
            s.friends.renamed(s.player.friends.get(hidden), "renamedhid", false);
            assertTrue(s.player.friends.containsKey(hash("renamedhid")), version + ": stored under its new name");
            List<Outbound> sent = s.client.taken(Outbound.class);
            assertTrue(sent.stream().noneMatch(o -> o instanceof Outbound.FriendUpdate || o instanceof Outbound.FriendList),
                version + ": nothing of a friend not held: " + sent);
            long held = s.client.friends.get(5);
            s.friends.renamed(s.player.friends.get(held), "renamedheld", false);
            assertTrue(s.client.friends.contains(hash("renamedheld")), version + ": the client holds the new name");
            s.holdsWhatTheServerSays();
        }
    }

    @Test
    void ignores_past_the_cap_stay_ignored_and_their_renames_are_not_sent() throws Exception {
        for (int version : new int[] {38, 177, 235, 10010}) {
            Setup s = new Setup(version, 0, 150);
            int length = s.player.profile.maxIgnore();
            s.client.taken(Outbound.class);
            s.friends.renamed(ignoreName(149), "ignorednew", false);
            assertTrue(s.player.ignores.contains(hash("ignorednew")), version + ": still ignored");
            assertEquals(List.of(), s.client.taken(Outbound.IgnoreRenamed.class), version + ": no rename of an ignore not held");
            s.friends.renamed(ignoreName(0), "ignoredone", false);
            assertEquals(1, s.client.taken(Outbound.IgnoreRenamed.class).size(), version + ": a held ignore's rename");
            assertEquals(length, s.client.ignores.size(), version);
            s.friends.handle(s.player, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "latecomer");
            assertEquals(length, s.client.ignores.size(), version + ": a list past the cap refuses another");
        }
    }

    /** A peer online here with no settings: one who blocks no one and has no lists. */
    private record Open(long usernameHash) implements Peer {
        @Override
        public String username() {
            return Logins.hashToUsername(usernameHash);
        }

        @Override
        public String formerName() {
            return "";
        }

        @Override
        public int blockPrivate() {
            return 0;
        }

        @Override
        public boolean friendsWith(long h) {
            return false;
        }

        @Override
        public boolean ignoring(long h) {
            return false;
        }

        @Override
        public boolean isMod() {
            return false;
        }

        @Override
        public boolean hasElevatedPrivileges() {
            return false;
        }

        @Override
        public int icon() {
            return 0;
        }

        @Override
        public int index() {
            return 2;
        }
    }

    @Test
    void private_messages_reach_and_leave_friends_the_client_lacks() throws Exception {
        Setup s = new Setup(177, 210, 0);
        long hidden = s.player.friends.lastKey();
        assertFalse(s.client.friends.contains(hidden));
        assertEquals(Friends.Delivery.DELIVERED, Friends.delivery(s.player, new Open(hidden)), "a message to a friend not held goes");
        s.client.taken(Outbound.class);
        s.friends.everyone(new Notice.PrivateMessage(hidden, s.player.friends.get(hidden), 0, "hello", 0, 1));
        assertEquals(1, s.client.taken(Outbound.PrivateMessage.class).size(), "a message from a friend not held arrives");
        s.holdsWhatTheServerSays();
    }

    /**
     * Whatever a script does, in any order: friends added from another realm's session, removed by the client or there,
     * renamed, logging out, a full list's refusals and ignores added and renamed, the client holds no more than its
     * lists' lengths and the friends the server says it holds.
     */
    @Test
    void no_sequence_of_changes_passes_the_clients_lists() throws Exception {
        for (int version : new int[] {38, 177, 199, 235, 10010}) {
            Setup s = new Setup(version, 180, 90);
            Random r = new Random(version);
            int fresh = 0;
            for (int step = 0; step < 600; step++) {
                List<Long> stored = List.copyOf(s.player.friends.keySet());
                long any = stored.isEmpty() ? hash("nobody") : stored.get(r.nextInt(stored.size()));
                switch (r.nextInt(9)) {
                    case 0, 1 -> {
                        String name = "fresh" + fresh++;
                        s.friends.everyone(new Notice.Socials(s.player.usernameHash,
                            new Notice.SocialChange.FriendAdded(hash(name), name, "")));
                    }
                    case 2 -> {
                        if (!s.client.friends.isEmpty()) {
                            long gone = s.client.friends.get(r.nextInt(s.client.friends.size()));
                            s.client.friends.remove(Long.valueOf(gone));
                            s.friends.handle(s.player, Inbound.Op.SOCIAL_REMOVE_FRIEND, Logins.hashToUsername(gone));
                        }
                    }
                    case 3 -> {
                        if (!s.client.friends.contains(any)) {
                            s.friends.handle(s.player, Inbound.Op.SOCIAL_REMOVE_FRIEND, Logins.hashToUsername(any));
                        }
                    }
                    case 4 -> s.friends.everyone(new Notice.Socials(s.player.usernameHash, new Notice.SocialChange.FriendRemoved(any)));
                    case 5 -> {
                        if (s.player.friends.containsKey(any)) {
                            s.friends.renamed(s.player.friends.get(any), "fresh" + fresh++, r.nextBoolean());
                        }
                    }
                    case 6 -> s.friends.everyone(new Notice.LoggedOut(any, Logins.hashToUsername(any), ""));
                    case 7 -> {
                        String name = "fresh" + fresh++;
                        s.backbone.put(new Backbone.Account(name, "", 10));
                        s.friends.handle(s.player, Inbound.Op.SOCIAL_ADD_FRIEND, name);
                    }
                    default -> {
                        String name = "fresh" + fresh++;
                        s.friends.everyone(new Notice.Socials(s.player.usernameHash, new Notice.SocialChange.IgnoreAdded(hash(name), 0L)));
                        if (!s.player.ignores.isEmpty()) {
                            long ignored = s.player.ignores.get(r.nextInt(s.player.ignores.size()));
                            s.friends.renamed(Logins.hashToUsername(ignored), "fresh" + fresh++, false);
                        }
                    }
                }
                s.holdsWhatTheServerSays();
            }
        }
    }

    @Test
    void every_familys_lists_are_its_clients_arrays() {
        int[][] lengths = {{38, 50, 50}, {69, 50, 50}, {115, 100, 50}, {140, 100, 50}, {177, 100, 50}, {196, 200, 50},
            {198, 200, 50}, {199, 200, 50}, {201, 200, 100}, {202, 200, 100}, {203, 200, 100}, {235, 200, 100}, {10010, 200, 100}};
        for (int[] l : lengths) {
            ClientProfile p = ClientProfile.of(l[0], ClientProfile.LoginLimits.NONE, false);
            assertEquals(l[1], p.maxFriends(), l[0] + "'s friends");
            assertEquals(l[2], p.maxIgnore(), l[0] + "'s ignores");
            assertEquals(Set.of(235, 10010).contains(l[0]), !p.friendListWhole(), l[0] + ": a list sent as updates");
        }
    }
}
