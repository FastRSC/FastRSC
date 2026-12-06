package orsc;

/**
 * What the client knows of its world: the cache it reads, and the flags the server's config packet sets (each {@code
 * S_} field named as the client's {@code Config} names it). The client keeps these in statics; here each world has its
 * own, so worlds whose flags differ can be drawn side by side. Every flag starts false, as the server's own defaults.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L1321">PacketHandler: the config packet</a>
 */
public final class Config {

    public static boolean DEBUG = false;

    /** The directory holding the client cache's {@code video/}. */
    public final String cacheDir;

    public boolean S_SPAWN_AUCTION_NPCS;
    public boolean S_WANT_BANK_NOTES;
    public boolean S_RIGHT_CLICK_BANK;
    public boolean S_RIGHT_CLICK_TRADE;
    public boolean S_WANT_EQUIPMENT_TAB;
    public boolean S_WANT_LEFTCLICK_WEBS;
    public boolean S_BATCH_PROGRESSION;
    public boolean S_WANT_CUSTOM_SPRITES;
    public boolean S_WANT_CUSTOM_LANDSCAPE;
    public boolean S_SHOW_UNIDENTIFIED_HERB_NAMES;
    public boolean S_IMPROVED_ITEM_OBJECT_NAMES;
    public boolean S_WANT_EXTENDED_CATS_BEHAVIOR;
    public boolean S_WANT_CERT_AS_NOTES;
    public boolean S_WANT_OPENPK_POINTS;
    public boolean S_ALLOW_BEARDED_LADIES;
    public boolean S_PRIDE_MONTH;
    /** A line over a head keeps its colour across its breaks (Config.java:122). */
    public boolean S_WANT_FIXED_OVERHEAD_CHAT;

    public Config(String cacheDir) {
        this.cacheDir = cacheDir;
    }
}
