package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A party made by the create option, which has no name (InterfaceOptionHandler.java:522-524), three
 * deliberate deviations (design §2, U15, U72): its invitation goes out with an empty name, where upstream's {@code writeString} of the null
 * throws and logs the inviter out (PartyInvite.java:142, PacketBuilder.java:166-167); the party list sorts it first,
 * where upstream's {@code compareTo} throws (PartyManager.java:19-24); and a player joining is announced in party chat,
 * which upstream's test of a name against itself by reference never lets out (Party.java:41). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class PartyInviteTest {

    private static Inbound.Options option(int value, int id) {
        return new Inbound.Options(Inbound.Op.INTERFACE_OPTIONS, 12, value, 0, 0, 0, 0, null, id, 0, 0, null, null, null);
    }

    private static String text(Player p) {
        return new String(p.out.take(), StandardCharsets.ISO_8859_1);
    }

    @Test
    void anUnnamedPartyInvitesListsAndAnnouncesItsMembers() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player leader = TestWorld.player(world, "leader", 1, 120, 648);
        Player invited = TestWorld.player(world, "invited", 2, 121, 648);
        Player other = TestWorld.player(world, "other", 3, 122, 648);
        List<Player> online = List.of(leader, invited, other);
        Parties parties = new Parties(world, () -> online, i -> online.get(i - 1));

        parties.handle(leader, option(0, 0));
        parties.handle(other, option(0, 0));
        assertEquals(null, leader.party.name, "made by the create option");
        text(leader);
        text(invited);

        parties.handle(leader, option(2, invited.index));
        assertTrue(invited.partyInvite != null, "invited");
        text(leader);

        parties.handle(invited, option(3, 0));
        assertEquals(leader.party, invited.party, "joined");
        assertTrue(text(leader).contains("invited has joined the party!"), "the leader is told");
        assertTrue(text(invited).contains("invited has joined the party!"), "the joiner is told");
        assertFalse(text(other).contains("has joined the party!"), "another party is not");

        parties.handle(leader, option(8, 0));
        assertEquals(2, world.parties.size(), "two unnamed parties listed");
    }

    /**
     * The invitation tells the invitee whether the party's leader shares loot and experience, which {@code ::shareloot}
     * and {@code ::shareexp} switch (PartyInvite.java:121-131, RegularPlayer.java:778-810).
     */
    @Test
    void anInvitationSaysWhatTheLeaderShares() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player leader = TestWorld.player(world, "leader", 1, 120, 648);
        Player looter = TestWorld.player(world, "looter", 2, 121, 648);
        Player learner = TestWorld.player(world, "learner", 3, 122, 648);
        List<Player> online = List.of(leader, looter, learner);
        Parties parties = new Parties(world, () -> online, i -> online.get(i - 1));
        parties.handle(leader, option(0, 0));
        String members = "@whi@[@gre@Party@whi@]@yel@1 @whi@members. ";

        leader.party.leader.shareLoot = 1;
        parties.handle(leader, option(2, looter.index));
        String told = text(looter);
        assertTrue(told.contains(members + "(Loot Sharing) - @gre@YES"), told);
        assertTrue(told.contains(members + "(Exp Sharing) - @red@NO"), told);

        leader.party.leader.shareLoot = 0;
        leader.party.leader.shareExp = 1;
        parties.handle(leader, option(2, learner.index));
        told = text(learner);
        assertTrue(told.contains(members + "(Loot Sharing) - @red@NO"), told);
        assertTrue(told.contains(members + "(Exp Sharing) - @gre@YES"), told);
    }
}
