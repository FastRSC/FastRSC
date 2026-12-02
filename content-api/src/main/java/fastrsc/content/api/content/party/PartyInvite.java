package fastrsc.content.api.content.party;

/**
 * Upstream's {@code PartyInvite} (com/openrsc/server/content/party/PartyInvite.java): a view of the invitation the
 * engine's parties hold for a player ({@code Player.partyInvite}).
 */
public class PartyInvite {

    private final fastrsc.content.api.model.entity.player.Player invited;

    public PartyInvite(fastrsc.content.api.model.entity.player.Player invited) {
        this.invited = invited;
    }

    /** PartyInvite.java:159-168, the engine's ({@code Parties.accept}) of the invitation the player holds. */
    public void accept() {
        invited.getWorld().engine().acceptPartyInvite.accept(invited.engine().partyInvite);
    }
}
