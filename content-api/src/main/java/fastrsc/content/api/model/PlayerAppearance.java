package fastrsc.content.api.model;

import fastrsc.content.api.external.NPCDef;
import fastrsc.server.model.player.NpcAppearance;
import fastrsc.server.model.player.Player;

/**
 * Upstream's {@code PlayerAppearance} (model/PlayerAppearance.java): the colours, the head and body sprites, and the
 * NPC it may impersonate. A player's is the colours its engine player holds with that player's current
 * {@link Player.Impersonation}, the state upstream's one object carries, so every view of one appearance object
 * impersonates together; one content makes starts impersonating nothing.
 */
public final class PlayerAppearance {

    private final byte hairColour;
    private final byte topColour;
    private final byte trouserColour;
    private final byte skinColour;
    private final int head;
    private final int body;
    private final Player.Impersonation impersonation;

    /** PlayerAppearance.java:52-60. */
    public PlayerAppearance(int hairColour, int topColour, int trouserColour, int skinColour, int head, int body) {
        this(hairColour, topColour, trouserColour, skinColour, head, body, new Player.Impersonation());
    }

    private PlayerAppearance(int hairColour, int topColour, int trouserColour, int skinColour, int head, int body,
            Player.Impersonation impersonation) {
        this.hairColour = (byte) hairColour;
        this.topColour = (byte) topColour;
        this.trouserColour = (byte) trouserColour;
        this.skinColour = (byte) skinColour;
        this.head = head;
        this.body = body;
        this.impersonation = impersonation;
    }

    /** The appearance the engine player has now. */
    public static PlayerAppearance of(Player p) {
        return new PlayerAppearance(p.hairColour, p.topColour, p.trouserColour, p.skinColour, p.headSprite, p.bodySprite, p.impersonation);
    }

    /** Makes this {@code p}'s appearance: its colours, sprites and impersonation (PlayerSettings.java:115-117). */
    public void applyTo(Player p) {
        p.hairColour = hairColour;
        p.topColour = topColour;
        p.trouserColour = trouserColour;
        p.skinColour = skinColour;
        p.headSprite = head;
        p.bodySprite = body;
        p.impersonation = impersonation;
    }

    /** PlayerAppearance.java:58-62. */
    public byte getHairColour() {
        NpcAppearance npc = impersonation.npc;
        return npc == null ? hairColour : (byte) npc.shownHair();
    }

    /** PlayerAppearance.java:64-66. */
    public byte getHairColourSave() {
        return hairColour;
    }

    /** PlayerAppearance.java:73-75: the first five skin colours. */
    public byte getSkinColour() {
        return getSkinColour(4);
    }

    /** PlayerAppearance.java:77-81. */
    public byte getSkinColour(int limit) {
        NpcAppearance npc = impersonation.npc;
        return npc == null ? skinColour : (byte) npc.shownSkin(limit);
    }

    /** PlayerAppearance.java:83-85. */
    public byte getSkinColourSave() {
        return skinColour;
    }

    /** PlayerAppearance.java:116-120. */
    public byte getTopColour() {
        NpcAppearance npc = impersonation.npc;
        return npc == null ? topColour : (byte) npc.shownTop();
    }

    /** PlayerAppearance.java:122-124. */
    public byte getTopColourSave() {
        return topColour;
    }

    /** PlayerAppearance.java:126-130. */
    public byte getTrouserColour() {
        NpcAppearance npc = impersonation.npc;
        return npc == null ? trouserColour : (byte) npc.shownTrousers();
    }

    /** PlayerAppearance.java:132-134. */
    public byte getTrouserColourSave() {
        return trouserColour;
    }

    public int getHead() {
        return head;
    }

    public int getBody() {
        return body;
    }

    /** PlayerAppearance.java:91-105: head, body, then the trousers' 3; no trousers are ever hidden. */
    public int getSprite(int pos) {
        return switch (pos) {
            case 0 -> head;
            case 1 -> body;
            case 2 -> 3;
            default -> 0;
        };
    }

    /** PlayerAppearance.java:112-114. */
    public int[] getSprites() {
        return new int[] {head, body, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0};
    }

    /** PlayerAppearance.java:180-182. */
    public boolean isImpersonatingNpc() {
        return impersonation.npc != null;
    }

    /**
     * PlayerAppearance.java:184-187: shown in the NPC's colours, which are read as the definition holds them; nothing
     * writes a definition's colours after load.
     */
    public void setNpcAppearance(NPCDef n) {
        impersonation.npc = new NpcAppearance(n.hairColour, n.topColour, n.bottomColour, n.skinColour);
    }

    /** PlayerAppearance.java:189-191. */
    public void restorePlayerAppearance() {
        impersonation.npc = null;
    }
}
