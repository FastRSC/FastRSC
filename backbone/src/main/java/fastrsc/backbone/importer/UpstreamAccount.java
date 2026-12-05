package fastrsc.backbone.importer;

import java.util.List;
import java.util.Map;

/**
 * One upstream account as its server's database holds it (database/mysql/core.sql and its patches and add-ons at
 * {@code 273e630b6}), every table the importer reads, nothing translated yet.
 *
 * @param skills by the skills tables' column name (a skill's short name, lower-cased, MySqlQueries.java:54-63): current
 *     level, maximum level, experience
 * @param equipped the {@code equipped} add-on's items, which keep no slot: a world places each by its definition
 * @param bankPresets the {@code bankpresets} add-on's rows in {@code id} order, as the database holds them: a MySQL
 *     server writes each preset's bytes as a BLOB (MySqlGameDatabase.java:1722-1746), a SQLite one as hex text in
 *     apostrophes (SqliteGameDatabase.java:147-164, bank_presets.xml:7-8, NamedParameterQuery.java:84-85)
 * @param leftovers rows of tables the schema has no place for yet, by table, each row by column
 * @param security the recovery questions, their pending change, the contact details, the recovery attempts and the
 *     security change rows
 */
public record UpstreamAccount(long id, String username, String formerName, String pass, String salt, int groupId, int x, int y,
        int fatigue, int combatStyle, int blockChat, int blockPrivate, int blockTrade, int blockDuel, boolean cameraAuto,
        boolean oneMouse, boolean soundOff, int hairColour, int topColour, int trouserColour, int skinColour, int headSprite,
        int bodySprite, boolean male, long creationDate, String creationIp, long loginDate, String loginIp, String banned,
        String muted, int offences, int kills, int deaths, int npcKills, int questPoints, Map<String, long[]> skills,
        List<Item> inventory, List<Item> equipped, List<Item> bank, List<Cache> cache, List<int[]> quests,
        Map<Integer, Integer> npcKillCounts, List<Friend> friends, List<Ignore> ignores, IronMan ironMan,
        List<FormerName> formerNames, List<Map<String, Object>> auctions, List<Map<String, Object>> expiredAuctions,
        List<Map<String, Object>> bankPresets, Map<String, List<Map<String, Object>>> leftovers, Security security) {

    /** An item: its {@code itemstatuses} row, in the container's slot order. */
    public record Item(int catalogId, int amount, boolean noted, boolean wielded, int durability) {}

    /** A {@code player_cache} row: type 0 Integer, 1 String, 2 Boolean, 3 Long. */
    public record Cache(int type, String key, String value) {}

    public record Friend(long hash, String name, String formerName) {}

    public record Ignore(long hash, long formerHash) {}

    public record IronMan(int mode, int restriction, int hcDeath) {}

    public record FormerName(String name, int changeType, long time, String whoChanged, String reason) {}

    /**
     * The account's security rows: {@code player_recovery} and {@code player_change_recovery}, each null when absent
     * (core.sql:352-372, :316-334, each keyed by {@code playerID}); its {@code player_contact_details}, null when absent
     * (core.sql:337-349); its {@code recovery_attempts} in {@code dbid} order (core.sql:443-452); and its
     * {@code player_security_changes} in {@code id} order (core.sql:375-385).
     */
    public record Security(Recovery recovery, Recovery pendingRecovery, ContactDetails contactDetails, List<RecoveryAttempt> attempts,
            List<SecurityChange> changes) {
        public static final Security NONE = new Security(null, null, null, List.of(), List.of());

        public boolean isEmpty() {
            return recovery == null && pendingRecovery == null && contactDetails == null && attempts.isEmpty() && changes.isEmpty();
        }
    }

    /**
     * Five questions and their five answers as stored, hashed as passwords with the account's salt
     * (RecoveryChangeRequest.java:115-119), when (seconds) and where set; the two passwords before the current one as
     * stored, null when unset or in a pending change.
     */
    public record Recovery(List<String> questions, List<String> answers, long dateSet, String ipSet, String previousPass,
            String earlierPass) {}

    public record ContactDetails(String fullName, String zipCode, String country, String email, long dateModified, String ip) {}

    public record RecoveryAttempt(String username, long time, String ip) {}

    /** {@code eventAlias}, {@code date} in seconds (Query.java:15), {@code ip} and {@code message} as stored. */
    public record SecurityChange(String event, long date, String ip, String message) {}
}
