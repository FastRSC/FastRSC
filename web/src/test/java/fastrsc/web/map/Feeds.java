package fastrsc.web.map;

import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/** A world's feed frames handed to a hub as its feed client hands them, for tests outside this package. */
public final class Feeds {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    /** {@link FeedWorld#HIDDEN_STAFF}. */
    public static final int HIDDEN_STAFF = (int) FeedWorld.HIDDEN_STAFF;

    private Feeds() {}

    /** Applies the JSON feed frame {@code frame} to world {@code number} of {@code hub} and sends it on. */
    public static void publish(WorldHub hub, int number, String frame) {
        FeedWorld w = hub.worlds().stream().filter(f -> f.number() == number).findFirst().orElseThrow();
        hub.publish(w, w.apply(MAPPER.readTree(frame), System.currentTimeMillis()));
    }

    /** World {@code number}'s hello, of realm {@code realm}. */
    public static String hello(int number, String realm) {
        return "{\"e\":\"hello\",\"d\":{\"world\":" + number + ",\"realm\":\"" + realm + "\",\"name\":\"W" + number
                + "\",\"interval\":1,\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    }

    /** A full tick of {@code rows}, each a {@link #player}. */
    public static String full(long tick, String... rows) {
        return "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"full\":true,\"players\":{\"u\":[" + String.join(",", rows)
                + "]}}}";
    }

    /** A tick that updates {@code rows}, each a {@link #player}. */
    public static String update(long tick, String... rows) {
        return "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"players\":{\"u\":[" + String.join(",", rows) + "]}}}";
    }

    /** A tick that removes the players at {@code keys}. */
    public static String removed(long tick, long... keys) {
        StringBuilder k = new StringBuilder();
        for (long key : keys) {
            k.append(k.isEmpty() ? "" : ",").append(key);
        }
        return "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"players\":{\"r\":[" + k + "]}}}";
    }

    /** A player row: key, tile ({@code z} absolute), name, flags and staff group. */
    public static String player(long key, int x, int z, String name, int flags, int group) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,7,10,23,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + "," + group + "]";
    }
}
