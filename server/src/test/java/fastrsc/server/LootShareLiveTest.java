package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A member of a party whose leader shares loot is shared an item only while its owner is online and in the party, as
 * upstream's own fix {@code dc246fad1} has it: a deliberate deviation (design §2, U160). At {@code 273e630b6} such a
 * member is given every ground item (GroundItem.java:107-117), so another player's drop shows from its first tick and
 * is taken in its owner's private minute. On a live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class LootShareLiveTest {

    /** {@code ItemId.COINS} and {@code ItemId.BONES}. */
    private static final int COINS = 10;
    private static final int BONES = 20;
    private static final int X = 120;
    private static final int Y = 648;

    @Test
    @SuppressWarnings("try")
    void a_member_takes_the_leaders_drop_and_not_a_strangers(@TempDir Path dir) throws Exception {
        try (LiveWorld live = boot(dir);
                LiveWorld.Client leader = live.logIn("sharer");
                LiveWorld.Client member = live.logIn("partner");
                LiveWorld.Client stranger = live.logIn("stranger")) {
            GroundItem[] dropped = live.call(() -> {
                GameWorld world = live.server.world();
                party(world, "sharer", "partner");
                return new GroundItem[] {drop(world, "stranger", COINS), drop(world, "sharer", BONES)};
            });
            assertTrue(live.call(() -> invisible(live, dropped[0], "partner")), "a stranger's drop, in its private minute");
            assertFalse(live.call(() -> invisible(live, dropped[1], "partner")), "the loot-sharing leader's drop");
            member.send(247, take(COINS));
            live.ticks(3);
            assertFalse(live.<Boolean>of("partner", p -> p.inventory.stream().anyMatch(i -> i.id == COINS)), "the stranger's coins not taken");
            member.send(247, take(BONES));
            LiveWorld.waitFor(() -> live.of("partner", p -> p.inventory.stream().anyMatch(i -> i.id == BONES)), "the leader's bones taken");
            assertTrue(live.call(() -> !dropped[0].removed), "the coins still on the ground");
        }
    }

    @Test
    @SuppressWarnings("try")
    void a_drop_shows_to_a_member_once_its_owner_joins_the_party(@TempDir Path dir) throws Exception {
        try (LiveWorld live = boot(dir);
                LiveWorld.Client leader = live.logIn("sharer");
                LiveWorld.Client member = live.logIn("partner");
                LiveWorld.Client stranger = live.logIn("stranger")) {
            GroundItem coins = live.call(() -> {
                GameWorld world = live.server.world();
                party(world, "sharer", "partner");
                return drop(world, "stranger", COINS);
            });
            live.ticks(3);
            assertFalse(live.<Boolean>of("partner", p -> p.view.sees(coins)), "the stranger's coins, in their private minute");
            live.call(() -> {
                Party party = player(live.server.world(), "sharer").party;
                Player joining = player(live.server.world(), "stranger");
                Party.Member m = new Party.Member(joining.username);
                m.player = joining;
                party.members.add(m);
                joining.party = party;
                return null;
            });
            live.ticks(2);
            assertTrue(live.<Boolean>of("partner", p -> p.view.sees(coins)), "the coins of a member now");
        }
    }

    private static LiveWorld boot(Path dir) throws Exception {
        return LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("sharer", 10, X, Y),
                new LiveWorld.Character("partner", 10, X, Y), new LiveWorld.Character("stranger", 10, X, Y));
    }

    /** A party of {@code names}, the first its leader, sharing loot. Game thread. */
    private static void party(GameWorld world, String... names) {
        Party party = new Party();
        for (String name : names) {
            Player p = player(world, name);
            Party.Member m = new Party.Member(p.username);
            m.player = p;
            if (party.leader == null) {
                m.rank = Party.LEADER;
                m.shareLoot = 1;
                party.leader = m;
            }
            party.members.add(m);
            p.party = party;
        }
        world.parties.add(party);
    }

    /** {@code owner}'s fresh drop on the party's tile. Game thread. */
    private static GroundItem drop(GameWorld world, String owner, int id) {
        GroundItem g = new GroundItem(id, 1, false, player(world, owner).usernameHash, world.gameTime(), X, Y, null);
        world.ground.add(g);
        world.regions.add(g);
        return g;
    }

    private static boolean invisible(LiveWorld live, GroundItem g, String viewer) {
        GameWorld world = live.server.world();
        return fastrsc.server.view.ViewUpdater.itemInvisibleTo(world, g, player(world, viewer));
    }

    private static Player player(GameWorld world, String name) {
        return world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    private static byte[] take(int id) {
        return ByteBuffer.allocate(6).putShort((short) X).putShort((short) Y).putShort((short) id).array();
    }
}
