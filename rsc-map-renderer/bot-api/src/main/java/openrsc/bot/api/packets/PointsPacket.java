package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;

/**
 * An OpenPK points interface option, numbered as the server's {@code PointsOptions}: options up to
 * {@link #SAVE_PRESET} carry {@code amount} (points to spend or take back, or coins), the presets after it
 * nothing. Ignored unless {@code want_openpk_points}.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/InterfaceOptionHandler.java#L738">InterfaceOptionHandler.handlePoints</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/parsers/impl/PayloadCustomParser.java#L998">PayloadCustomParser, the points option</a>
 */
public record PointsPacket(int option, int amount) implements Packet {

    public static final int REDUCE_DEFENSE = 0;
    public static final int INCREASE_DEFENSE = 1;
    public static final int INCREASE_ATTACK = 2;
    public static final int INCREASE_STRENGTH = 3;
    public static final int INCREASE_RANGED = 4;
    public static final int INCREASE_PRAYER = 5;
    public static final int INCREASE_MAGIC = 6;
    public static final int REDUCE_ATTACK = 7;
    public static final int REDUCE_STRENGTH = 8;
    public static final int REDUCE_RANGED = 9;
    public static final int REDUCE_PRAYER = 10;
    public static final int REDUCE_MAGIC = 11;
    public static final int POINTS_TO_GP = 12;
    public static final int SAVE_PRESET = 13;
    public static final int LOAD_PRESET1 = 14;
    public static final int LOAD_PRESET2 = 15;
    public static final int LOAD_PRESET3 = 16;
    public static final int LOAD_PRESET4 = 17;
    public static final int LOAD_PRESET5 = 18;
}
