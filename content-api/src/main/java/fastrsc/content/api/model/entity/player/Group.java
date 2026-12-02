package fastrsc.content.api.model.entity.player;

import fastrsc.content.api.model.world.World;
import java.util.HashMap;

/** Upstream's {@code Group} (com/openrsc/server/model/entity/player/Group.java): the staff ranks and how they show. */
public class Group {

    public static final int OWNER = 0;
    public static final int ADMIN = 1;
    public static final int SUPER_MOD = 2;
    public static final int MOD = 3;
    public static final int DEV = 5;
    public static final int EVENT = 7;
    public static final int PLAYER_MOD = 8;
    private static final int TESTER = 9;
    public static final int USER = 10;

    /** Group.java:20-32. */
    public static final HashMap<Integer, String> GROUP_NAMES = new HashMap<Integer, String>();

    static {
        GROUP_NAMES.put(OWNER, "Owner");
        GROUP_NAMES.put(ADMIN, "Admin");
        GROUP_NAMES.put(SUPER_MOD, "Super Moderator");
        GROUP_NAMES.put(MOD, "Moderator");
        GROUP_NAMES.put(DEV, "Developer");
        GROUP_NAMES.put(EVENT, "Event");
        GROUP_NAMES.put(PLAYER_MOD, "Player Moderator");
        GROUP_NAMES.put(TESTER, "Tester");
        GROUP_NAMES.put(USER, "User");
    }

    /** Group.java:34-52. */
    public static String getGlobalMessageName(int groupID) {
        switch (groupID) {
            case OWNER:
            case ADMIN:
                return "Admin";
            case SUPER_MOD:
            case MOD:
                return "Mod";
            case DEV:
            case EVENT:
                return "Event";
            case PLAYER_MOD:
                return "Pmod";
            case TESTER:
            case USER:
            default:
                return "";
        }
    }

    /** Group.java:54-77: a colour per staff rank, where the world shows custom ranks. */
    public static String getNameColour(World world, int groupID) {
        if (!world.getServer().getConfig().WANT_CUSTOM_RANK_DISPLAY) {
            return "";
        }
        switch (groupID) {
            case OWNER:
                return "@dcy@";
            case ADMIN:
                return "@gre@";
            case SUPER_MOD:
                return "@blu@";
            case MOD:
                return "@bl1@";
            case DEV:
                return "@red@";
            case EVENT:
                return "@eve@";
            case PLAYER_MOD:
            case TESTER:
            case USER:
            default:
                return "";
        }
    }

    /** Group.java:79-100: always empty, its sprites commented out upstream. */
    public static String getNameSprite(int groupID) {
        return "";
    }

    /** Group.java:102-104. */
    public static String getStaffPrefix(World world, int groupID) {
        return getNameSprite(groupID) + getNameColour(world, groupID);
    }
}
