package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.ClientProfile.Family;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A friend's world as the clients before 205 are sent it, in one byte, and read it: the 177 client's status, 0 offline, 99
 * this world, any other "is on world" that number (mudclient177-deob {@code mudclient.java:11138-11146}), 115's this world
 * 10 (Payload115Generator.java:364, :371); a 204 client's, 255 this world, below 200 "is on world" the byte less 9, from
 * 200 "is on classic" less 219 (rsc-c {@code src/ui/social-tab.c:252-268}). A friend on another world is shown on its
 * own number wherever the client can show it, and otherwise online on a world the client cannot number, never offline nor
 * here, a deliberate deviation (design §2, D-friend-world-number).
 */
class FriendWorldTest {

    private static final List<Family> BYTE_WIDE = List.of(Family.R115, Family.R140, Family.R177, Family.R196, Family.R198,
            Family.R199, Family.R201, Family.R202, Family.R203);

    /** What the family's client shows for the byte. */
    private static String shown(Family family, int b) {
        if (family == Family.R203) {
            return b == 0 ? "offline" : b == 255 ? "here" : b < 200 ? "world " + (b - 9) : "classic " + (b - 219);
        }
        int here = family == Family.R115 ? 10 : 99;
        return b == 0 ? "offline" : b == here ? "here" : "world " + b;
    }

    /** The byte {@code family} is sent for a friend of {@code status}, on world {@code world} (0 for this one). */
    private static int sent(Family family, int status, int world) {
        Outbox o = new Outbox();
        Codecs.generator(family, null).send(new Outbound.FriendUpdate("Bob", "", status, status == 0 ? "" : "1", world), o);
        byte[] out = o.take();
        assertEquals(3 + 8 + 1, out.length, family + " world " + world);
        return out[out.length - 1] & 0xFF;
    }

    @Test
    void a_friend_on_another_world_is_shown_on_its_number_or_online_unnumbered() {
        for (Family family : BYTE_WIDE) {
            for (int world = 1; world <= 65_535; world++) {
                String shown = shown(family, sent(family, 4, world));
                boolean numbered = family == Family.R203 ? world <= 190 : world <= 254 && world != 99 && !(family == Family.R115 && world == 10);
                String unnumbered = family == Family.R203 ? "classic 0" : "world 255";
                assertEquals(numbered ? "world " + world : unnumbered, shown, family + " world " + world);
            }
        }
    }

    /** The user's worlds: authentic's 1 to 5 are shown as themselves, Cabbage's 1001 to 1005 online unnumbered. */
    @Test
    void the_users_worlds() {
        for (Family family : BYTE_WIDE) {
            for (int world = 1; world <= 5; world++) {
                assertEquals("world " + world, shown(family, sent(family, 4, world)), family + " world " + world);
            }
            for (int world = 1001; world <= 1005; world++) {
                assertEquals(family == Family.R203 ? "classic 0" : "world 255", shown(family, sent(family, 4, world)),
                        family + " world " + world);
            }
        }
    }

    /** A friend offline, or online here, as upstream sends it (ActionSender.java:604-619). */
    @Test
    void offline_and_here_are_upstreams() {
        for (Family family : BYTE_WIDE) {
            assertEquals("offline", shown(family, sent(family, 0, 0)), family.toString());
            assertEquals("here", shown(family, sent(family, 6, 0)), family.toString());
            int here = family == Family.R203 ? 255 : family == Family.R115 ? 10 : 99;
            assertEquals(here, sent(family, 6, 0), family.toString());
        }
    }

    /** The friend list at login carries each friend's world as its update does. */
    @Test
    void the_friend_list_carries_the_same_bytes() {
        int[] worlds = {0, 1, 5, 99, 190, 191, 254, 255, 256, 1001, 1005, 65_535};
        for (Family family : BYTE_WIDE) {
            List<Outbound.FriendUpdate> friends = new ArrayList<>();
            for (int i = 0; i < worlds.length; i++) {
                friends.add(new Outbound.FriendUpdate("Friend" + i, "", worlds[i] == 0 ? 6 : 4, "1", worlds[i]));
            }
            friends.add(new Outbound.FriendUpdate("Gone", "", 0, "", 0));
            Outbox o = new Outbox();
            Codecs.generator(family, null).send(new Outbound.FriendList(friends), o);
            byte[] out = o.take();
            assertEquals(friends.size(), out[3] & 0xFF);
            for (int i = 0; i < friends.size(); i++) {
                Outbound.FriendUpdate f = friends.get(i);
                assertEquals(sent(family, f.onlineStatus(), f.worldNumber()), out[4 + i * 9 + 8] & 0xFF, family + " friend " + i);
            }
        }
    }
}
