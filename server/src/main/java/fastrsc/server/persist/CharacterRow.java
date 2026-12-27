package fastrsc.server.persist;

import java.util.List;
import java.util.Map;

/**
 * A character as the store keeps it: what a save writes and a login loads.
 *
 * @param password the stored password: a bcrypt hash, or plain for an account the test capability
 *     auto-created
 * @param lastLogin game-time seconds of the last login, 0 for none yet
 * @param presets each bank preset by its slot; null where the world keeps none, which leaves the stored ones as they
 *     are, as a world without {@code want_bank_presets} neither loads nor saves them (PlayerService.java:312-318,
 *     GameDatabase.java:895-948)
 * @param xp the experience by skill, in quarter points: the true count, never negative ({@code Xp.stored})
 * @param expCaps {@code Skills.expCaps} (Skills.java:28, :220-224): by skill, the wall second it first reached the
 *     experience limit, 0 for never; null where it is not known, which leaves the stored ones as they are
 * @param accountVersion the version of the account's state the row's group and user flags are (docs/account-changes.md
 *     §4.6), 0 where it is not known; no save writes it
 * @param accountBanned the account's ban as the row read it, on the deployment's clock (0 none, -1 for good, else its
 *     end); no save writes it
 * @param userFlags the user's mutes and map opt-out as the row read them; no save writes them
 * @param recoveryChangeSet the wall second the account's pending change of its recovery questions was asked at, as the
 *     row read it, 0 for none ({@code loadPlayerLastRecoveryChangeRequest}, PlayerService.java:388-395); no save writes it
 * @param socials where its friends, ignores and privacy settings stand among the changes the bus orders; a save writes them
 *     as it says (D-socials-every-realm)
 */
public record CharacterRow(
        long id,
        String username,
        String password,
        int groupId,
        int x,
        int y,
        long createdAt,
        long lastLogin,
        String lastIp,
        int fatigue,
        int combatStyle,
        int questPoints,
        int[] level,
        int[] maxLevel,
        long[] xp,
        List<Slot> inventory,
        List<Slot> equipment,
        List<Slot> bank,
        Map<String, Object> cache,
        Map<Integer, Integer> quests,
        Map<Integer, Integer> kills,
        Appearance appearance,
        Counts counts,
        Settings settings,
        IronMan ironMan,
        List<Friend> friends,
        List<Ignore> ignores,
        List<Preset> presets,
        long[] expCaps,
        long accountVersion,
        long accountBanned,
        CharacterStore.UserFlags userFlags,
        long recoveryChangeSet,
        SocialsAt socials) {

    /** This row with these friends, ignores, settings, cache and place among the changes the bus orders. */
    public CharacterRow withSocials(List<Friend> friends, List<Ignore> ignores, Settings settings, Map<String, Object> cache,
            SocialsAt socials) {
        return new CharacterRow(id, username, password, groupId, x, y, createdAt, lastLogin, lastIp, fatigue, combatStyle, questPoints,
                level, maxLevel, xp, inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan, friends,
                ignores, presets, expCaps, accountVersion, accountBanned, userFlags, recoveryChangeSet, socials);
    }

    /** This row at {@code socials} among the changes the bus orders. */
    public CharacterRow withSocials(SocialsAt socials) {
        return withSocials(friends, ignores, settings, cache, socials);
    }

    /** A row no bus orders the socials of. */
    public CharacterRow(long id, String username, String password, int groupId, int x, int y, long createdAt, long lastLogin,
            String lastIp, int fatigue, int combatStyle, int questPoints, int[] level, int[] maxLevel, long[] xp, List<Slot> inventory,
            List<Slot> equipment, List<Slot> bank, Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills,
            Appearance appearance, Counts counts, Settings settings, IronMan ironMan, List<Friend> friends, List<Ignore> ignores,
            List<Preset> presets, long[] expCaps, long accountVersion, long accountBanned, CharacterStore.UserFlags userFlags,
            long recoveryChangeSet) {
        this(id, username, password, groupId, x, y, createdAt, lastLogin, lastIp, fatigue, combatStyle, questPoints, level, maxLevel, xp,
                inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan, friends, ignores, presets, expCaps,
                accountVersion, accountBanned, userFlags, recoveryChangeSet, SocialsAt.UNORDERED);
    }

    /** A row of an account whose pending recovery change is not known: none. */
    public CharacterRow(long id, String username, String password, int groupId, int x, int y, long createdAt, long lastLogin,
            String lastIp, int fatigue, int combatStyle, int questPoints, int[] level, int[] maxLevel, long[] xp, List<Slot> inventory,
            List<Slot> equipment, List<Slot> bank, Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills,
            Appearance appearance, Counts counts, Settings settings, IronMan ironMan, List<Friend> friends, List<Ignore> ignores,
            List<Preset> presets, long[] expCaps, long accountVersion, long accountBanned, CharacterStore.UserFlags userFlags) {
        this(id, username, password, groupId, x, y, createdAt, lastLogin, lastIp, fatigue, combatStyle, questPoints, level, maxLevel, xp,
                inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan, friends, ignores, presets, expCaps,
                accountVersion, accountBanned, userFlags, 0);
    }

    /** A row of a user whose flags are not known: none. */
    public CharacterRow(long id, String username, String password, int groupId, int x, int y, long createdAt, long lastLogin,
            String lastIp, int fatigue, int combatStyle, int questPoints, int[] level, int[] maxLevel, long[] xp, List<Slot> inventory,
            List<Slot> equipment, List<Slot> bank, Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills,
            Appearance appearance, Counts counts, Settings settings, IronMan ironMan, List<Friend> friends, List<Ignore> ignores,
            List<Preset> presets, long[] expCaps, long accountVersion, long accountBanned) {
        this(id, username, password, groupId, x, y, createdAt, lastLogin, lastIp, fatigue, combatStyle, questPoints, level, maxLevel, xp,
                inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan, friends, ignores, presets, expCaps,
                accountVersion, accountBanned, CharacterStore.UserFlags.NONE);
    }

    /** A row of an account whose version is not known. */
    public CharacterRow(long id, String username, String password, int groupId, int x, int y, long createdAt, long lastLogin,
            String lastIp, int fatigue, int combatStyle, int questPoints, int[] level, int[] maxLevel, long[] xp, List<Slot> inventory,
            List<Slot> equipment, List<Slot> bank, Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills,
            Appearance appearance, Counts counts, Settings settings, IronMan ironMan, List<Friend> friends, List<Ignore> ignores,
            List<Preset> presets, long[] expCaps) {
        this(id, username, password, groupId, x, y, createdAt, lastLogin, lastIp, fatigue, combatStyle, questPoints, level, maxLevel, xp,
                inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan, friends, ignores, presets, expCaps,
                0, 0);
    }

    /** A row with no experience cap known: a save of it leaves the stored ones as they are. */
    public CharacterRow(long id, String username, String password, int groupId, int x, int y, long createdAt, long lastLogin,
            String lastIp, int fatigue, int combatStyle, int questPoints, int[] level, int[] maxLevel, long[] xp, List<Slot> inventory,
            List<Slot> equipment, List<Slot> bank, Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills,
            Appearance appearance, Counts counts, Settings settings, IronMan ironMan, List<Friend> friends, List<Ignore> ignores,
            List<Preset> presets) {
        this(id, username, password, groupId, x, y, createdAt, lastLogin, lastIp, fatigue, combatStyle, questPoints, level, maxLevel, xp,
                inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan, friends, ignores, presets, null);
    }

    /** Experience held as ints, a new character's or an upstream row's, as a row keeps it: each int unsigned. */
    public static long[] xp(int[] xp) {
        long[] out = new long[xp.length];
        for (int i = 0; i < xp.length; i++) {
            out[i] = Integer.toUnsignedLong(xp[i]);
        }
        return out;
    }

    /**
     * The players table's privacy and game settings: block chat, private, trade and duel (0 none, 1 non-friends, 2 all),
     * auto camera, one mouse button, sound off (GameDatabase.java:822-833).
     */
    public record Settings(int blockChat, int blockPrivate, int blockTrade, int blockDuel, boolean cameraAuto, boolean oneMouse,
            boolean soundOff) {
        /** The players table's column defaults (core.sqlite:248-254). */
        public static final Settings DEFAULT = new Settings(0, 0, 0, 0, true, false, false);
    }

    /** The {@code ironman} table's row (GameDatabase.java:812-816); null for a character with none saved. */
    public record IronMan(int mode, int restriction, int hcDeath) {}

    /** A {@code friends} row: the friend's hash, its name as it was added and its former name. */
    public record Friend(long hash, String name, String formerName) {}

    /** An {@code ignores} row: the ignored hash and its former name's. */
    public record Ignore(long hash, long formerHash) {}

    /** The players table's {@code kills}, {@code deaths} and {@code npc_kills}: players killed and deaths to one in the wilderness, NPCs killed. */
    public record Counts(int pkKills, int pkDeaths, int npcKills) {}

    /** The players table's appearance columns: colours, head and body sprites, and sex. */
    public record Appearance(int hairColour, int topColour, int trouserColour, int skinColour, int headSprite, int bodySprite,
            boolean male) {}

    /** One item in a container, at its slot. */
    public record Slot(int slot, int id, int amount, boolean noted, boolean wielded) {}

    /**
     * A {@code bankpresets} row (add_bank_presets.sql): the inventory it loads, by inventory slot, and the equipment, by
     * equipment slot; an empty slot has no entry.
     */
    public record Preset(List<Slot> inventory, List<Slot> equipment) {
        public static final Preset EMPTY = new Preset(List.of(), List.of());
    }

    /** {@code count} empty presets: a character none was saved for. */
    public static List<Preset> noPresets(int count) {
        return java.util.Collections.nCopies(count, Preset.EMPTY);
    }
}
