package fastrsc.content.api.content.party;

import fastrsc.content.api.model.world.World;
import java.util.ArrayList;

/**
 * Upstream's {@code Party} (content/party/Party.java): a view of the engine's party ({@code model.player.Party}), one per
 * party, so content's comparisons by identity hold (RegularPlayer.java:732).
 */
public final class Party {

    private final World world;
    private final fastrsc.server.model.player.Party party;

    private Party(World world, fastrsc.server.model.player.Party party) {
        this.world = world;
        this.party = party;
    }

    /** The view of {@code party}, made on first use. */
    public static Party of(World world, fastrsc.server.model.player.Party party) {
        if (party == null) {
            return null;
        }
        if (party.content instanceof Party view) {
            return view;
        }
        Party view = new Party(world, party);
        party.content = view;
        return view;
    }

    /** Party.java:175-182: the list to every member still attached. */
    public void sendParty() {
        for (fastrsc.server.model.player.Party.Member m : party.members) {
            if (m.player != null) {
                fastrsc.server.player.Parties.sendParty(world.engine(), m.player);
            }
        }
    }

    /** Party.java:55-86, the engine's ({@code Parties.removePlayer}). */
    public void removePlayer(String username) {
        world.engine().removeFromParty.accept(party, username);
    }

    /** Party.java:140-147: the first member of the name, ignoring case. */
    public PartyPlayer getPlayer(String username) {
        fastrsc.server.model.player.Party.Member m = party.member(username);
        return m == null ? null : new PartyPlayer(world, m);
    }

    /** Party.java:149-151: the members in order. */
    public ArrayList<PartyPlayer> getPlayers() {
        ArrayList<PartyPlayer> out = new ArrayList<>(party.members.size());
        for (fastrsc.server.model.player.Party.Member m : party.members) {
            out.add(new PartyPlayer(world, m));
        }
        return out;
    }

    /** Party.java:208-210. */
    public PartyPlayer getLeader() {
        return party.leader == null ? null : new PartyPlayer(world, party.leader);
    }
}
