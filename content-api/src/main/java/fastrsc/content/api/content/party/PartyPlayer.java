package fastrsc.content.api.content.party;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code PartyPlayer} (content/party/PartyPlayer.java): a view of the engine's member ({@code Party.Member}). */
public class PartyPlayer {

    private final World world;
    private final fastrsc.server.model.player.Party.Member member;

    PartyPlayer(World world, fastrsc.server.model.player.Party.Member member) {
        this.world = world;
        this.member = member;
    }

    /** PartyPlayer.java:28-30. */
    public String getUsername() {
        return member.username;
    }

    /** PartyPlayer.java:36-38: null while the member is not attached. */
    public Player getPlayerReference() {
        return world.player(member.player);
    }

    /** PartyPlayer.java:44-46. */
    public boolean isOnline() {
        return member.online();
    }

    public PartyRank getRank() {
        return PartyRank.getRankFor(member.rank);
    }

    public int getShareLoot() {
        return member.shareLoot;
    }

    public int getShareExp() {
        return member.shareExp;
    }

    public void setShareLoot(int shareLoot) {
        member.shareLoot = shareLoot;
    }

    public void setShareExp(int shareExp) {
        member.shareExp = shareExp;
    }
}
