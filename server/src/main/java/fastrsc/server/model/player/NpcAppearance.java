package fastrsc.server.model.player;

/**
 * An NPC's colours as a player impersonating it is shown in them ({@code PlayerAppearance.npcAppearance},
 * PlayerAppearance.java:19-20, :184-187): each mapped to the nearest colour a player can wear when an appearance
 * block is written (:58-61, :77-80, :116-129). The definition's colours are read as loaded; nothing writes them later.
 */
public record NpcAppearance(int hairColour, int topColour, int bottomColour, int skinColour) {

    /** PlayerAppearance.java:69: the hair colours a player can have, by index. */
    private static final int[] HAIR = {0xffc030, 0xffa040, 0x805030, 0x604020, 0x303030, 0xff6020, 0xff4000, 0xffffff, 0x00ff00, 0x00ffff};

    /** PlayerAppearance.java:137: the top and trouser colours, by index. */
    private static final int[] CLOTHING = {0xff0000, 0xff8000, 0xffe000, 0xa0e000, 0x00e000, 0x008000, 0x00a080, 0x00b0ff, 0x0080ff,
        0x0030f0, 0xe000e0, 0x303030, 0x604000, 0x805000, 0xffffff};

    /** {@code playerSkinColors} (PlayerAppearance.java:25-46): the players' own five, then the unlockable ones. */
    private static final int[] SKIN = {
        0xECDED0, 0xCCB366, 0xB38C40, 0x997326, 0x906020,
        0x000000, 0x000004, 0x0066FF, 0x009000, 0x3CB371,
        0x55BFEE, 0x55CFFF, 0x604020, 0x663300, 0x6F5737,
        0x705010, 0x804000, 0x996633, 0x999999, 0xAC9E90,
        0xDCC399, 0xDCCEA0, 0xDCFFD0, 0xDD3040, 0xEADED2,
        0xECEED0, 0xECFED0, 0xECFFD0, 0xFCEEE0, 0xFF3333,
        0xFF9F55, 0xFFDED2, 0xFFFEF0, 0xFFFFFF,
        0x00A0A0, 0xFFFF00, 0xFF69B4, 0x0180A2, 0x86668e, 0x663399, 0xB5FF1D, 0xA0C0C0, 0x608080,
    };

    /** {@code getHairColour} while impersonating (PlayerAppearance.java:58-61, :68-71). */
    public int shownHair() {
        return nearest(hairColour, HAIR, Integer.MAX_VALUE);
    }

    /** {@code getTopColour} while impersonating (PlayerAppearance.java:116-119, :136-139). */
    public int shownTop() {
        return nearest(topColour, CLOTHING, Integer.MAX_VALUE);
    }

    /** {@code getTrouserColour} while impersonating (PlayerAppearance.java:126-129). */
    public int shownTrousers() {
        return nearest(bottomColour, CLOTHING, Integer.MAX_VALUE);
    }

    /** {@code getSkinColour(limit)} while impersonating: the nearest of the first {@code limit} + 1 (PlayerAppearance.java:77-80, :87-89). */
    public int shownSkin(int limit) {
        return nearest(skinColour, SKIN, limit);
    }

    /**
     * Skin colour {@code index} of a player's own, past a viewer's {@code limit}, as the nearest within it, an NPC's way;
     * the first for an index past the table (design §2, U260).
     */
    public static int nearestSkin(int index, int limit) {
        return index >= 0 && index < SKIN.length ? nearest(SKIN[index], SKIN, limit) : 0;
    }

    /** {@code distanceBetweenColours} (PlayerAppearance.java:194-207): the channels' differences summed. */
    private static int distance(int a, int b) {
        return Math.abs(((a & 0xFF0000) >> 16) - ((b & 0xFF0000) >> 16)) + Math.abs(((a & 0xFF00) >> 8) - ((b & 0xFF00) >> 8))
                + Math.abs((a & 0xFF) - (b & 0xFF));
    }

    /**
     * {@code getNearestColour(colour, available, limit)} (PlayerAppearance.java:213-238): a colour of 5 or under is the
     * table's 0x303030 when it has one within the limit; otherwise the first of the least distance among the first
     * {@code limit} + 1, as a byte.
     */
    private static int nearest(int colour, int[] available, int limit) {
        if (colour <= 5) {
            for (int i = 0; i < available.length && i <= limit; i++) {
                if (available[i] == 0x303030) {
                    return (byte) (i & 0xFF);
                }
            }
        }
        int smallest = 0;
        int smallestDistance = distance(colour, available[0]);
        for (int i = 1; i < available.length && i <= limit; i++) {
            int d = distance(colour, available[i]);
            if (d < smallestDistance) {
                smallest = i;
                smallestDistance = d;
            }
        }
        return (byte) (smallest & 0xFF);
    }
}
