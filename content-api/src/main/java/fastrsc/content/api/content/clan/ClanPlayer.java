package fastrsc.content.api.content.clan;

import fastrsc.server.social.ClanState;

/** Upstream's {@code ClanPlayer} (com/openrsc/server/content/clan/ClanPlayer.java), as ported content reaches it: a view over the engine's member. */
public class ClanPlayer {

    private final ClanState.Member member;

    public ClanPlayer(ClanState.Member member) {
        this.member = member;
    }

    public String getUsername() {
        return member.username;
    }
}
