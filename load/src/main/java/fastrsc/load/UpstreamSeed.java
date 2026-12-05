package fastrsc.load;

import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;
import java.util.Map;

/**
 * The bench's rows into upstream's MySQL schema, as upstream's server would hold them after the characters played:
 * {@code players}, the three stat tables and {@code capped_experience} (GameDatabase.java:350-362's registration),
 * every item as an {@code itemstatuses} row under its own id with its {@code invitems}, {@code bank} or {@code equipped}
 * row (MySqlQueries.java:108-121), {@code quests}, {@code player_cache} with upstream's type codes (PlayerService.java:
 * 142-160), {@code npckills} and {@code friends}. Skill columns are the short names lowercased, as
 * MySqlQueries.java:54-62 names them.
 */
final class UpstreamSeed {

    private UpstreamSeed() {}

    static void seed(Connection c, List<CharacterRow> rows, SkillTable skills) throws SQLException {
        c.setAutoCommit(false);
        StringBuilder cols = new StringBuilder();
        StringBuilder marks = new StringBuilder();
        for (String s : skills.shortNames()) {
            cols.append(", `").append(s.toLowerCase()).append('`');
            marks.append(", ?");
        }
        long itemId = 1;
        try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT COALESCE(MAX(itemID), 0) FROM itemstatuses")) {
            rs.next();
            itemId = rs.getLong(1) + 1;
        }
        try (PreparedStatement player = c.prepareStatement("INSERT INTO players (username, email, pass, salt, group_id, combat, skill_total,"
                + " x, y, fatigue, combatstyle, block_chat, block_private, block_trade, block_duel, cameraauto, onemouse, soundoff,"
                + " haircolour, topcolour, trousercolour, skincolour, headsprite, bodysprite, male, creation_date, creation_ip,"
                + " login_date, login_ip, kills, npc_kills, deaths, quest_points)"
                + " VALUES (?, '', ?, '', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, '127.0.0.1', ?, ?, ?, ?, ?, ?)",
                Statement.RETURN_GENERATED_KEYS);
                PreparedStatement cur = c.prepareStatement("INSERT INTO curstats (playerID" + cols + ") VALUES (?" + marks + ")");
                PreparedStatement max = c.prepareStatement("INSERT INTO maxstats (playerID" + cols + ") VALUES (?" + marks + ")");
                PreparedStatement exp = c.prepareStatement("INSERT INTO experience (playerID" + cols + ") VALUES (?" + marks + ")");
                PreparedStatement capped = c.prepareStatement("INSERT INTO capped_experience (playerID) VALUES (?)");
                PreparedStatement status = c.prepareStatement("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded, durability)"
                        + " VALUES (?, ?, ?, ?, ?, 0)");
                PreparedStatement inv = c.prepareStatement("INSERT INTO invitems (playerID, itemID, slot) VALUES (?, ?, ?)");
                PreparedStatement bank = c.prepareStatement("INSERT INTO bank (playerID, itemID, slot) VALUES (?, ?, ?)");
                PreparedStatement worn = c.prepareStatement("INSERT INTO equipped (playerID, itemID) VALUES (?, ?)");
                PreparedStatement quest = c.prepareStatement("INSERT INTO quests (playerID, id, stage) VALUES (?, ?, ?)");
                PreparedStatement cache = c.prepareStatement("INSERT INTO player_cache (playerID, `type`, `key`, `value`) VALUES (?, ?, ?, ?)");
                PreparedStatement kills = c.prepareStatement("INSERT INTO npckills (npcID, playerID, killCount) VALUES (?, ?, ?)");
                PreparedStatement friend = c.prepareStatement("INSERT INTO friends (playerID, friend, friendName, friendFormerName)"
                        + " VALUES (?, ?, ?, ?)")) {
            int n = 0;
            for (CharacterRow r : rows) {
                int total = 0;
                for (int m : r.maxLevel()) {
                    total += m;
                }
                CharacterRow.Appearance a = r.appearance();
                CharacterRow.Settings s = r.settings();
                int k = 1;
                player.setString(k++, r.username());
                player.setString(k++, r.password());
                player.setInt(k++, r.groupId());
                player.setInt(k++, 3);
                player.setInt(k++, total);
                player.setInt(k++, r.x());
                player.setInt(k++, r.y());
                player.setInt(k++, r.fatigue());
                player.setInt(k++, r.combatStyle());
                player.setInt(k++, s.blockChat());
                player.setInt(k++, s.blockPrivate());
                player.setInt(k++, s.blockTrade());
                player.setInt(k++, s.blockDuel());
                player.setInt(k++, s.cameraAuto() ? 1 : 0);
                player.setInt(k++, s.oneMouse() ? 1 : 0);
                player.setInt(k++, s.soundOff() ? 1 : 0);
                player.setInt(k++, a.hairColour());
                player.setInt(k++, a.topColour());
                player.setInt(k++, a.trouserColour());
                player.setInt(k++, a.skinColour());
                player.setInt(k++, a.headSprite());
                player.setInt(k++, a.bodySprite());
                player.setInt(k++, a.male() ? 1 : 0);
                player.setLong(k++, r.lastLogin());
                player.setString(k++, r.lastIp());
                player.setInt(k++, r.counts().pkKills());
                player.setInt(k++, r.counts().npcKills());
                player.setInt(k++, r.counts().pkDeaths());
                player.setInt(k++, r.questPoints());
                player.executeUpdate();
                long pid;
                try (ResultSet keys = player.getGeneratedKeys()) {
                    keys.next();
                    pid = keys.getLong(1);
                }
                stats(cur, pid, r.level());
                stats(max, pid, r.maxLevel());
                stats(exp, pid, r.xp());
                capped.setLong(1, pid);
                capped.addBatch();
                for (CharacterRow.Slot slot : r.inventory()) {
                    item(status, itemId, slot);
                    inv.setLong(1, pid);
                    inv.setLong(2, itemId++);
                    inv.setInt(3, slot.slot());
                    inv.addBatch();
                }
                for (CharacterRow.Slot slot : r.bank()) {
                    item(status, itemId, slot);
                    bank.setLong(1, pid);
                    bank.setLong(2, itemId++);
                    bank.setInt(3, slot.slot());
                    bank.addBatch();
                }
                for (CharacterRow.Slot slot : r.equipment()) {
                    item(status, itemId, new CharacterRow.Slot(slot.slot(), slot.id(), slot.amount(), slot.noted(), true));
                    worn.setLong(1, pid);
                    worn.setLong(2, itemId++);
                    worn.addBatch();
                }
                for (Map.Entry<Integer, Integer> q : r.quests().entrySet()) {
                    quest.setLong(1, pid);
                    quest.setInt(2, q.getKey());
                    quest.setInt(3, q.getValue());
                    quest.addBatch();
                }
                for (Map.Entry<String, Object> e : r.cache().entrySet()) {
                    cache.setLong(1, pid);
                    cache.setInt(2, switch (e.getValue()) {
                        case Integer i -> 0;
                        case Boolean b -> 2;
                        case Long l -> 3;
                        default -> 1;
                    });
                    cache.setString(3, e.getKey());
                    cache.setString(4, String.valueOf(e.getValue()));
                    cache.addBatch();
                }
                for (Map.Entry<Integer, Integer> e : r.kills().entrySet()) {
                    kills.setInt(1, e.getKey());
                    kills.setLong(2, pid);
                    kills.setInt(3, e.getValue());
                    kills.addBatch();
                }
                for (CharacterRow.Friend f : r.friends()) {
                    friend.setLong(1, pid);
                    friend.setLong(2, f.hash());
                    friend.setString(3, f.name());
                    friend.setString(4, f.formerName());
                    friend.addBatch();
                }
                if (++n % 100 == 0) {
                    flush(cur, max, exp, capped, status, inv, bank, worn, quest, cache, kills, friend);
                    c.commit();
                }
            }
            flush(cur, max, exp, capped, status, inv, bank, worn, quest, cache, kills, friend);
            c.commit();
        }
    }

    /** Experience as upstream's int columns hold it: the count's low 32 bits, read back signed. */
    private static void stats(PreparedStatement p, long pid, long[] values) throws SQLException {
        int[] ints = new int[values.length];
        for (int i = 0; i < values.length; i++) {
            ints[i] = (int) values[i];
        }
        stats(p, pid, ints);
    }

    private static void stats(PreparedStatement p, long pid, int[] values) throws SQLException {
        p.setLong(1, pid);
        for (int i = 0; i < values.length; i++) {
            p.setInt(i + 2, values[i]);
        }
        p.addBatch();
    }

    private static void item(PreparedStatement status, long itemId, CharacterRow.Slot slot) throws SQLException {
        status.setLong(1, itemId);
        status.setInt(2, slot.id());
        status.setInt(3, slot.amount());
        status.setInt(4, slot.noted() ? 1 : 0);
        status.setInt(5, slot.wielded() ? 1 : 0);
        status.addBatch();
    }

    private static void flush(PreparedStatement... ps) throws SQLException {
        for (PreparedStatement p : ps) {
            p.executeBatch();
        }
    }
}
