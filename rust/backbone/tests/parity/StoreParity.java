import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.HostedDesired;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.NoBus;
import fastrsc.backbone.social.PgClanTables;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.Handoff;
import fastrsc.server.digest.Digest;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.EngineLinks;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.ClanTables;
import fastrsc.server.persist.Handover;
import fastrsc.server.persist.HostedMemory;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;

/**
 * The Java store's side of rust/backbone/tests/parity.rs, run on the server's jar against the Postgres the test started:
 *
 * <ul>
 *   <li>{@code migrate <host:port> <user> <database>}: the schema migrated into an empty database;
 *   <li>{@code seed <host:port> <user> <out>}: a scratch database, one world's store on it, and a script of the store's
 *       calls run on it, each written to {@code <out>/ops.txt} with what it answered and the rows it saved and read
 *       ({@code <out>/<n>.dump}, the form of rust/server/src/persist/dump.rs), for the Rust store to run again;
 *   <li>{@code verify <host:port> <user> <database> <out>}: each character the script ended with, read from another
 *       store's database and compared with the script's;
 *   <li>{@code digests-seed <host:port> <user> <data root> <conf> <out>}: a scratch database, the conf's world's store on
 *       it, characters saved through it that fill every category of a saved character's digest, and
 *       {@code <out>/java.digests}: each stored character's digest as {@code GameServer.saved} computes it
 *       ({@code Logins.offlinePlayers}, the presets emptied, {@code Digest.saved}), a line each of its name and every
 *       category's hash, then {@code json} and the text {@code GameServer.saved} answers;
 *   <li>{@code digests <host:port> <user> <database> <data root> <conf> <file>}: the same of another store's database,
 *       into {@code <file>}.
 * </ul>
 */
public final class StoreParity {
    static final int[] LEVELS = {1, 1, 1, 10, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1};
    static final int[] XP = {0, 0, 0, 4616, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0};

    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "migrate" -> Database.open(config(args[1], args[3], args[2], "fastrsc migrate")).close();
            case "seed" -> new StoreParity(args[1], args[2], Path.of(args[3])).seed();
            case "verify" -> verify(args[1], args[2], args[3], Path.of(args[4]));
            case "digests-seed" -> new StoreParity(args[1], args[2], Path.of(args[5])).digestsSeed(Path.of(args[3]), args[4]);
            case "digests" -> new StoreParity(args[1], args[2], null).digestsOf(args[3], Path.of(args[4]), args[5], Path.of(args[6]));
            default -> throw new IllegalArgumentException(args[0]);
        }
    }

    static Database.Config config(String host, String database, String user, String name) {
        return Database.Config.of("jdbc:postgresql://" + host + "/" + database, user, null, name).withPool(4);
    }

    // ---- the dump ----

    static String escape(String s) {
        if (s == null) {
            return "\\0";
        }
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '\\') {
                out.append("\\\\");
            } else if (c == ' ') {
                out.append("\\s");
            } else if (c >= 0x21 && c <= 0x7E) {
                out.append(c);
            } else {
                out.append(String.format("\\u%04x", (int) c));
            }
        }
        return out.toString();
    }

    static String numbers(int[] v) {
        StringBuilder o = new StringBuilder();
        for (int x : v) {
            o.append(o.isEmpty() ? "" : ",").append(x);
        }
        return o.isEmpty() ? "-" : o.toString();
    }

    static String numbers(long[] v) {
        StringBuilder o = new StringBuilder();
        for (long x : v) {
            o.append(o.isEmpty() ? "" : ",").append(x);
        }
        return o.isEmpty() ? "-" : o.toString();
    }

    static String slots(List<CharacterRow.Slot> slots) {
        StringBuilder o = new StringBuilder();
        for (CharacterRow.Slot s : slots) {
            o.append(o.isEmpty() ? "" : ";").append(s.slot()).append(':').append(s.id()).append(':').append(s.amount()).append(':')
                    .append(s.noted()).append(':').append(s.wielded());
        }
        return o.isEmpty() ? "-" : o.toString();
    }

    static String pairs(Map<Integer, Integer> m) {
        StringBuilder o = new StringBuilder();
        for (Map.Entry<Integer, Integer> e : m.entrySet()) {
            o.append(o.isEmpty() ? "" : ",").append(e.getKey()).append(':').append(e.getValue());
        }
        return o.isEmpty() ? "-" : o.toString();
    }

    static int type(Object v) {
        return switch (v) {
            case Integer i -> 0;
            case Boolean b -> 2;
            case Long l -> 3;
            default -> 1;
        };
    }

    static String dump(CharacterRow r) {
        StringBuilder o = new StringBuilder();
        o.append("id ").append(r.id()).append('\n');
        o.append("username ").append(escape(r.username())).append('\n');
        o.append("password ").append(escape(r.password())).append('\n');
        o.append("group ").append(r.groupId()).append('\n');
        o.append("tile ").append(r.x()).append(' ').append(r.y()).append('\n');
        o.append("created ").append(r.createdAt()).append('\n');
        o.append("lastLogin ").append(r.lastLogin()).append('\n');
        o.append("lastIp ").append(escape(r.lastIp())).append('\n');
        o.append("fatigue ").append(r.fatigue()).append('\n');
        o.append("combatStyle ").append(r.combatStyle()).append('\n');
        o.append("questPoints ").append(r.questPoints()).append('\n');
        o.append("level ").append(numbers(r.level())).append('\n');
        o.append("maxLevel ").append(numbers(r.maxLevel())).append('\n');
        o.append("xp ").append(numbers(r.xp())).append('\n');
        o.append("inventory ").append(slots(r.inventory())).append('\n');
        o.append("equipment ").append(slots(r.equipment())).append('\n');
        o.append("bank ").append(slots(r.bank())).append('\n');
        for (Map.Entry<String, Object> e : new TreeMap<>(r.cache()).entrySet()) {
            o.append("cache ").append(type(e.getValue())).append(' ').append(escape(e.getKey())).append(' ')
                    .append(escape(String.valueOf(e.getValue()))).append('\n');
        }
        o.append("quests ").append(pairs(r.quests())).append('\n');
        o.append("kills ").append(pairs(r.kills())).append('\n');
        CharacterRow.Appearance a = r.appearance();
        o.append("appearance ").append(a.hairColour()).append(' ').append(a.topColour()).append(' ').append(a.trouserColour()).append(' ')
                .append(a.skinColour()).append(' ').append(a.headSprite()).append(' ').append(a.bodySprite()).append(' ').append(a.male())
                .append('\n');
        o.append("counts ").append(r.counts().pkKills()).append(' ').append(r.counts().pkDeaths()).append(' ')
                .append(r.counts().npcKills()).append('\n');
        CharacterRow.Settings s = r.settings();
        o.append("settings ").append(s.blockChat()).append(' ').append(s.blockPrivate()).append(' ').append(s.blockTrade()).append(' ')
                .append(s.blockDuel()).append(' ').append(s.cameraAuto()).append(' ').append(s.oneMouse()).append(' ').append(s.soundOff())
                .append('\n');
        CharacterRow.IronMan m = r.ironMan();
        o.append("ironMan ").append(m == null ? "null" : m.mode() + " " + m.restriction() + " " + m.hcDeath()).append('\n');
        for (CharacterRow.Friend f : r.friends()) {
            o.append("friend ").append(f.hash()).append(' ').append(escape(f.name())).append(' ').append(escape(f.formerName())).append('\n');
        }
        for (CharacterRow.Ignore g : r.ignores()) {
            o.append("ignore ").append(g.hash()).append(' ').append(g.formerHash()).append('\n');
        }
        if (r.presets() == null) {
            o.append("presets null\n");
        } else {
            o.append("presets ").append(r.presets().size()).append('\n');
            for (CharacterRow.Preset p : r.presets()) {
                o.append("preset ").append(slots(p.inventory())).append(' ').append(slots(p.equipment())).append('\n');
            }
        }
        o.append("expCaps ").append(r.expCaps() == null ? "null" : numbers(r.expCaps())).append('\n');
        o.append("accountVersion ").append(r.accountVersion()).append('\n');
        o.append("accountBanned ").append(r.accountBanned()).append('\n');
        CharacterStore.UserFlags f = r.userFlags();
        o.append("userFlags ").append(f.muteExpires()).append(' ').append(f.globalMute()).append(' ').append(f.shadowMute()).append(' ')
                .append(f.mapHidden()).append('\n');
        o.append("recoveryChangeSet ").append(r.recoveryChangeSet()).append('\n');
        o.append("end\n");
        return o.toString();
    }

    // ---- the script ----

    final String host;
    final String user;
    final Path out;
    final List<String> ops = new ArrayList<>();
    int files;
    Database db;
    WorldNode node;
    PgCharacterStore store;
    /** Each name's row as its last claim returned it, and as its last login read it. */
    final Map<String, CharacterRow> claimed = new HashMap<>();
    final List<String> names = new ArrayList<>();
    final List<CompletableFuture<Void>> lazy = new ArrayList<>();
    /** What a new character of the realm starts with. */
    int[] levels = LEVELS;
    int[] xp = XP;

    StoreParity(String host, String user, Path out) {
        this.host = host;
        this.user = user;
        this.out = out;
    }

    PgCharacterStore open() {
        return new PgCharacterStore(node, new PgCharacterStore.RealmDefaults(216, 744, levels, xp), 1);
    }

    String file(CharacterRow row) throws IOException {
        String name = String.format("%03d.dump", files++);
        Files.writeString(out.resolve(name), dump(row));
        return name;
    }

    static String kind(Throwable t) {
        while (t instanceof CompletionException && t.getCause() != null) {
            t = t.getCause();
        }
        return "error " + t.getClass().getName();
    }

    /**
     * The staff's sanctions as content's {@code GameDatabase} asks for them: a ban and its lift, many banned and
     * lifted, mutes by character (one account named twice, one character no account has), mutes cleared by login IP,
     * and the reads of IPs, linked players and sanctions.
     */
    void sanctions(long alice, long bob, long carol) {
        answered("ban alice 1700100000000", store.ban("alice", 1_700_100_000_000L));
        answered("ban nobody -1", store.ban("nobody", -1));
        answered("ban alice 0", store.ban("alice", 0));
        answered("banall Bob\\s2,carol,nobody 1700200000000", store.banAll(List.of("Bob 2", "carol", "nobody"), 1_700_200_000_000L,
                List.of()));
        answered("banall Bob\\s2,carol 0", store.banAll(List.of("Bob 2", "carol"), 0, List.of()));
        answered("banall - 5", store.banAll(List.of(), 5, List.of()));
        answered("insertmute " + alice + "," + bob + "," + alice + ",987654321 mute_expires 1700300000000",
                store.insertMute("alice", List.of(alice, bob, alice, 987_654_321L), CharacterStore.Flag.MUTE_EXPIRES, 1_700_300_000_000L));
        answered("updatemute " + carol + " global_mute -1", store.updateMute("carol", List.of(carol), CharacterStore.Flag.GLOBAL_MUTE, -1));
        answered("updatemute " + alice + " mute_expires 0", store.updateMute("alice", List.of(alice), CharacterStore.Flag.MUTE_EXPIRES, 0));
        answered("insertmute - global_mute 9", store.insertMute("nobody", List.of(), CharacterStore.Flag.GLOBAL_MUTE, 9));
        answered("clearmutes 10.0.0.2", store.clearMutesByLoginIp("10.0.0.2"));
        answered("clearmutes 10.9.9.9", store.clearMutesByLoginIp("10.9.9.9"));
        answered("clearmutes 203.0.113.77", store.clearMutesByLoginIp("203.0.113.77"));
        for (String name : new String[] {"alice", "ALICE", "Bob 2", "nobody"}) {
            try {
                var ips = store.playerIps(name).join();
                op("playerips " + escape(name), ips.map(i -> escape(i.loginIp()) + " " + escape(i.creationIp())).orElse("-"));
            } catch (RuntimeException e) {
                op("playerips " + escape(name), kind(e));
            }
        }
        for (String ips : new String[] {"10.0.0.2,10.9.9.9", "::1", "203.0.113.77", "-"}) {
            try {
                StringBuilder out = new StringBuilder();
                for (var l : store.linkedPlayers(ips.equals("-") ? List.of() : List.of(ips.split(","))).join()) {
                    out.append(out.isEmpty() ? "" : ",").append(l.id()).append('/').append(escape(l.username())).append('/').append(l.banned())
                            .append('/').append(l.groupId()).append('/').append(l.muteExpires()).append('/').append(l.globalMute());
                }
                op("linked " + ips, out.toString());
            } catch (RuntimeException e) {
                op("linked " + ips, kind(e));
            }
        }
        for (String names : new String[] {"ALICE,Bob\\s2,nobody,carol", "-"}) {
            try {
                List<String> list = names.equals("-") ? List.of() : java.util.Arrays.stream(names.split(",")).map(n -> n.replace("\\s", " ")).toList();
                StringBuilder out = new StringBuilder();
                for (var e : new java.util.TreeMap<>(store.sanctions(list).join()).entrySet()) {
                    out.append(out.isEmpty() ? "" : ",").append(escape(e.getKey())).append('/').append(e.getValue().banned()).append('/')
                            .append(e.getValue().muteExpires()).append('/').append(e.getValue().globalMute());
                }
                op("sanctions " + names, out.toString());
            } catch (RuntimeException e) {
                op("sanctions " + names, kind(e));
            }
        }
    }

    /**
     * The account changes of staff commands (docs/account-changes.md §4.9): a kick of a session held here and of one no
     * world holds, a rank refused, a ban that kicks, a mute that tells its target, a password copied, no such account;
     * renames made by name and by character, asked again, taken, held, parked with the world holding the session and
     * made at its player's logout; a mute's lines to the user's other characters; and a stored tile moved, refused
     * while a world holds the character, and of a character there is none of.
     */
    void accountCommands() throws IOException {
        create("renamee", "pw", "10.1.1.1", 1_700_000_900L);
        long renamee = loadedId("renamee");
        command("erin", null, null, true, "alice", "kick", null, null, true, List.of());
        command("carol", null, null, true, "alice", "kick", null, null, true, List.of());
        command("alice", 3, null, false, "dave", "setgroup", null, 3, false, List.of("@whi@your group is set"));
        command("Bob 2", null, 1_700_400_000_000L, true, "alice", "ban", null, 0, false, List.of());
        command("erin", null, 1_700_400_000_000L, true, "alice", "ban", null, 0, false, List.of());
        command("dave", null, null, false, "alice", "mute", null, 2, false, List.of("muted", "for a while"),
                new CharacterStore.FlagChange(CharacterStore.Flag.MUTE_EXPIRES, 1_700_500_000_000L, CharacterStore.FlagMode.SET),
                new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 1_700_500_000_000L, CharacterStore.FlagMode.SET),
                new CharacterStore.FlagChange(CharacterStore.Flag.SHADOW_MUTE, false, CharacterStore.FlagMode.SET));
        command("dave", null, null, false, null, "copy password", "carol", null, false, null);
        command("DAVE", null, null, false, null, "copy password", "carol", null, false, null);
        command("nobody", 2, null, false, "alice", "setgroup", null, 1, false, List.of());
        rename(0, "renamee", "Renamed One", "renamee", 0, CharacterStore.Renaming.offline());
        rename(0, "renamee", "Renamed One", "renamee", 0, CharacterStore.Renaming.offline());
        rename(renamee, "Renamed One", "alice", "renamee", 0, CharacterStore.Renaming.offline());
        rename(renamee, "Renamed One", "renamee", "Renamed One", 2, CharacterStore.Renaming.offline());
        rename(renamee, "renamee", "RENAMEE", "renamee", 2, CharacterStore.Renaming.offline());
        rename(renamee, "RENAMEE", "renamee", "renamee", 2, CharacterStore.Renaming.offline());
        rename(0, "erin", "Erin Two", "erin", 0, CharacterStore.Renaming.offline());
        rename(0, "erin", "Erin Two", "erin", 0, CharacterStore.Renaming.park(List.of("@whi@you will be renamed"), "alice"));
        long epoch = store.epochOf(Logins.usernameToHash("erin"));
        rename(0, "erin", "Erin Two", "erin", 1, CharacterStore.Renaming.atLogout(epoch));
        rename(0, "Erin Two", "erin", "", 5, CharacterStore.Renaming.atLogout(epoch));
        rename(0, "nobody", "Someone", "nobody", 0, CharacterStore.Renaming.offline());
        answered("tellother erin muted|again", store.tellOtherCharacters("erin", List.of("muted", "again")));
        answered("tellother alice muted", store.tellOtherCharacters("alice", List.of("muted")));
        answered("tellother nobody muted", store.tellOtherCharacters("nobody", List.of("muted")));
        answered("tellother alice -", store.tellOtherCharacters("alice", List.of()));
        long erin = loadedId("erin");
        long carol = loadedId("carol");
        answered("move carol " + carol + " 120 650", store.moveCharacter("carol", carol, 120, 650));
        answered("move erin " + erin + " 121 651", store.moveCharacter("erin", erin, 121, 651));
        answered("move nobody 987654321 1 2", store.moveCharacter("nobody", 987_654_321L, 1, 2));
        answered("move renamee " + renamee + " 122 652", store.moveCharacter("renamee", renamee, 122, 652));
        // A stored item gone or cut while its slot holds it as loaded, one its slot no longer holds left as it is
        // (U177), of carol as a world that went away leaves her: no world holds her session or her row.
        sql("UPDATE game_sessions SET world = NULL, instance = NULL WHERE account_id = (SELECT account_id FROM characters WHERE id = "
                + carol + ")");
        sql("UPDATE characters SET holder = 0 WHERE id = " + carol);
        CharacterRow carolRow = store.load("carol").join().orElseThrow();
        op("load carol", "row " + file(carolRow));
        for (int container = 0; container < 3; container++) {
            List<CharacterRow.Slot> slots = container == 0 ? carolRow.inventory() : container == 1 ? carolRow.equipment() : carolRow.bank();
            for (CharacterRow.Slot s : slots) {
                String slot = " " + container + " " + s.slot() + " " + s.id() + " " + s.amount() + " " + s.noted() + " " + s.wielded();
                answered("setamount carol " + carol + slot + " 1", store.setItemAmount("carol", carol, container, s, 1));
                answered("setamount carol " + carol + slot + " 2", store.setItemAmount("carol", carol, container, s, 2));
                CharacterRow.Slot cut = new CharacterRow.Slot(s.slot(), s.id(), 1, s.noted(), s.wielded());
                String cutSlot = " " + container + " " + cut.slot() + " " + cut.id() + " 1 " + cut.noted() + " " + cut.wielded();
                answered("removeitem carol " + carol + cutSlot, store.removeItem("carol", carol, container, cut));
                answered("removeitem carol " + carol + slot, store.removeItem("carol", carol, container, s));
            }
        }
        CharacterRow.Slot none = new CharacterRow.Slot(0, 10, 5, false, false);
        answered("removeitem nobody 987654321 0 0 10 5 false false", store.removeItem("nobody", 987_654_321L, 0, none));
        answered("setamount erin " + erin + " 2 0 10 5 false false 3", store.setItemAmount("erin", erin, 2, none, 3));
        loadedId("carol");
    }

    /** {@link #load}, its character's id answered: 0 for none. */
    long loadedId(String name) throws IOException {
        var row = store.load(name).join();
        op("load " + escape(name), row.isPresent() ? "row " + file(row.get()) : "none");
        return row.map(CharacterRow::id).orElse(0L);
    }

    /**
     * A staff command's account change: its outcome, and the state before and after it. {@code lines} null for a change
     * that is no command's.
     */
    void command(String name, Integer rank, Long banned, boolean kick, String issuer, String action, String passwordOf, Integer issuerGroup,
            boolean heldOnly, List<String> lines, CharacterStore.FlagChange... flags) {
        StringBuilder line = new StringBuilder("command ").append(escape(name)).append(' ').append(rank == null ? "-" : rank.toString())
                .append(' ').append(banned == null ? "-" : banned.toString()).append(' ').append(kick).append(' ')
                .append(issuer == null ? "-" : escape(issuer)).append(' ').append(escape(action)).append(' ')
                .append(passwordOf == null ? "-" : escape(passwordOf)).append(' ')
                .append(lines == null ? "-" : (issuerGroup == null ? "-" : issuerGroup.toString()) + ":" + heldOnly + ":"
                        + String.join("|", lines.stream().map(StoreParity::escape).toList()));
        for (CharacterStore.FlagChange f : flags) {
            line.append(' ').append(f.flag().key).append('=').append(f.value()).append(':').append(f.mode()).append(':').append(f.expected());
        }
        try {
            CharacterStore.ChangeOutcome o = store.changeAccount(new CharacterStore.AccountChange(name, rank, banned, List.of(flags), kick,
                    issuer, action, passwordOf, lines == null ? null : new CharacterStore.Command(issuerGroup, heldOnly, lines)), null).join();
            op(line.toString(), o.changed() + " " + state(o.before()) + " " + state(o.state()) + " " + o.heldBy() + " " + o.heldCharacter());
        } catch (RuntimeException e) {
            op(line.toString(), kind(e));
        }
    }

    /** A rename, by character ({@code characterId} not 0) or by name, as {@code how} meets a session held: what became of it. */
    void rename(long characterId, String oldName, String newName, String formerName, int changeType, CharacterStore.Renaming how) {
        CharacterStore.Rename r = new CharacterStore.Rename(characterId, oldName, newName, formerName,
                formerName.isEmpty() ? 0 : Logins.usernameToHash(formerName), changeType, 1_700_600_000L, "alice", "a reason");
        String line = "rename " + characterId + " " + escape(oldName) + " " + escape(newName) + " " + escape(formerName) + " " + r.formerHash()
                + " " + changeType + " " + how.park() + " " + how.logoutEpoch() + " " + escape(how.issuer()) + " "
                + (how.lines().isEmpty() ? "-" : String.join("|", how.lines().stream().map(StoreParity::escape).toList()));
        try {
            op(line, store.rename(r, how, null).join().name());
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    /** The login history's batch {@code n} of {@link #historyRows}, as the history's writer hands it to the store. */
    void history(long alice, long bob) {
        for (int n = 1; n <= 4; n++) {
            String line = "history " + n + " " + alice + " " + bob;
            try {
                store.loginHistory().write(historyRows(n, alice, bob));
                op(line, "ok");
            } catch (Exception e) {
                op(line, kind(e));
            }
        }
    }

    /**
     * The batches: opens with and without a snapshot and their clients' every field, one session opened twice, one opened
     * and closed together, a close of a session opened before, refusals of every response's kind; a close alone; a
     * refusal of a character no row has; none.
     */
    static List<fastrsc.server.persist.LoginHistory.Row> historyRows(int n, long alice, long bob) {
        var full = new fastrsc.server.persist.LoginHistory.Client("10.0.0.1", 43594, true, true, "Mozilla\0/5.0 \u00e9", "https://x", "1.2.3.4",
                "custom", 10010, true, 77L, "abc");
        var bare = new fastrsc.server.persist.LoginHistory.Client("[::1%2]", 0, false, null, null, null, null, null, 235, false, null, null);
        var odd = new fastrsc.server.persist.LoginHistory.Client("not an ip", -1, false, false, "ua\uD83D", "", "", "authentic", 0, false, null, "");
        var at = new fastrsc.server.persist.LoginHistory.Snapshot(120, 650, 3, 30, 100L, 2500L, 60_000L);
        var bareAt = new fastrsc.server.persist.LoginHistory.Snapshot(1, 2, null, 9, null, null, null);
        var s1 = new fastrsc.server.persist.LoginHistory.Session(1, 1_700_000_000_000L);
        var s2 = new fastrsc.server.persist.LoginHistory.Session(2, 1_700_000_001_000L);
        var s7 = new fastrsc.server.persist.LoginHistory.Session(7, 1_699_000_000_000L);
        return switch (n) {
            case 1 -> List.of(new fastrsc.server.persist.LoginHistory.OpenRow(s1, alice, "alice", bare, false, 0, null),
                    new fastrsc.server.persist.LoginHistory.OpenRow(s2, bob, "Bob 2", bare, true, 64, bareAt),
                    new fastrsc.server.persist.LoginHistory.OpenRow(s1, alice, "alice\0", full, false, 64, at),
                    new fastrsc.server.persist.LoginHistory.CloseRow(s2, 1_700_000_000_500L, fastrsc.server.persist.LoginHistory.End.KICKED,
                            "kicked by \0 staff", at),
                    new fastrsc.server.persist.LoginHistory.CloseRow(s7, 1_699_000_100_000L, fastrsc.server.persist.LoginHistory.End.SERVER_STOP,
                            null, null),
                    new fastrsc.server.persist.LoginHistory.RefusedRow(1_700_000_002_000L, "nobody", 0, odd, false, 3),
                    new fastrsc.server.persist.LoginHistory.RefusedRow(1_700_000_003_000L, "ALICE", alice, full, true, 99),
                    new fastrsc.server.persist.LoginHistory.RefusedRow(1_700_000_004_000L, "Bob 2", bob, bare, false, 12));
            case 2 -> List.of(new fastrsc.server.persist.LoginHistory.CloseRow(s1, 1_699_999_999_000L,
                    fastrsc.server.persist.LoginHistory.End.SESSION_LOST, "the logout's save was refused: another world holds the session", bareAt));
            case 3 -> List.of(new fastrsc.server.persist.LoginHistory.RefusedRow(1_700_000_005_000L, "ghost", 987_654_321L, bare, false, 14),
                    new fastrsc.server.persist.LoginHistory.RefusedRow(1_700_000_006_000L, "erin", 0, bare, false, 24));
            default -> List.of();
        };
    }

    void op(String line, String answer) {
        ops.add(line);
        ops.add("=> " + answer);
    }

    void create(String name, String password, String ip, long createdAt) throws IOException {
        String line = "create " + escape(name) + " " + escape(password) + " " + escape(ip) + " " + createdAt;
        try {
            CharacterRow row = store.create(new NewCharacter(name, password, ip, ip, 0, 216, 744, createdAt, 0, levels, xp)).join();
            names.add(name);
            op(line, "row " + file(row));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void load(String name) throws IOException {
        var row = store.load(name).join();
        op("load " + escape(name), row.isPresent() ? "row " + file(row.get()) : "none");
    }

    CharacterRow login(String name, boolean viaMap, byte[] token) throws IOException {
        String line = "login " + escape(name) + " " + viaMap + " " + (token == null ? "-" : java.util.HexFormat.of().formatHex(token));
        try {
            var read = store.loadForLogin(name, token).join();
            if (read.isEmpty()) {
                op(line, "none");
                return null;
            }
            String data = " " + escape(read.get().data().password()) + " " + escape(read.get().data().salt()) + " "
                    + read.get().data().banned() + " " + read.get().token();
            var row = store.claim(read.get().row(), viaMap).join();
            if (row.isEmpty()) {
                op(line, "refused" + data);
                return null;
            }
            claimed.put(name, row.get());
            op(line, "row " + file(row.get()) + data);
            return row.get();
        } catch (RuntimeException e) {
            op(line, kind(e));
            return null;
        }
    }

    record Save(CharacterRow row, boolean release, boolean periodic, int group, long joint, List<Handover> handovers,
            HostedMemory.Saved hosted) {

        Save(CharacterRow row, boolean release, boolean periodic, int group, long joint, List<Handover> handovers) {
            this(row, release, periodic, group, joint, handovers, null);
        }
    }

    static Save save(CharacterRow row, boolean release, boolean periodic) {
        return new Save(row, release, periodic, 0, 0, List.of());
    }

    /** The staff edits the next {@link #saveAll}'s first save carries. */
    List<fastrsc.server.persist.StaffEditDone> riding = List.of();

    void saveAll(Save... saves) throws IOException {
        List<CharacterStore.ToSave> asked = new ArrayList<>();
        List<String> lines = new ArrayList<>();
        for (Save s : saves) {
            List<fastrsc.server.persist.StaffEditDone> edits = riding;
            riding = List.of();
            StringBuilder d = new StringBuilder();
            for (fastrsc.server.persist.StaffEditDone x : edits) {
                d.append(d.isEmpty() ? " " : "^").append(x.requestId()).append('|').append(x.attempt()).append('|').append(escape(x.before()))
                        .append('|').append(escape(x.after())).append('|').append(escape(x.line()));
            }
            StringBuilder h = new StringBuilder();
            for (Handover x : s.handovers()) {
                h.append(h.isEmpty() ? "" : ";").append(x.pass()).append(':').append(x.pair()).append(':').append(x.giver()).append(':')
                        .append(x.taker()).append(':').append(x.item()).append(':').append(x.noted()).append(':').append(x.amount())
                        .append(':').append(escape(x.cause())).append(':').append(x.timeMs());
            }
            lines.add("save " + file(s.row()) + " " + s.release() + " " + s.periodic() + " " + s.group() + " " + s.joint() + " "
                    + (h.isEmpty() ? "-" : h) + d + (s.hosted() == null ? "" : " " + saved(s.hosted())));
            asked.add(new CharacterStore.ToSave(s.row(), s.release(), s.periodic(), s.group(), s.handovers(), s.joint(), edits,
                    s.hosted()));
        }
        CharacterStore.Asked answered = store.saveAll(asked);
        StringBuilder answer = new StringBuilder();
        for (int i = 0; i < saves.length; i++) {
            String done;
            try {
                answered.saves().get(i).join();
                done = "ok";
            } catch (RuntimeException e) {
                done = kind(e);
            }
            String durable;
            CompletableFuture<Void> d = answered.durable().get(i);
            if (done.equals("ok") && !d.isDone()) {
                lazy.add(d);
                durable = "lazy";
            } else {
                try {
                    d.join();
                    durable = "ok";
                } catch (RuntimeException e) {
                    durable = kind(e);
                }
            }
            answer.append(i == 0 ? "" : " | ").append(done).append(" / ").append(durable);
        }
        ops.add("saveall " + saves.length);
        ops.addAll(lines);
        ops.add("=> " + answer);
    }

    static String shown(AuctionStore.Answer a) {
        StringBuilder sb = new StringBuilder("a=");
        for (AuctionStore.Auction x : a.auctions()) {
            sb.append(x.id()).append('/').append(x.itemId()).append('/').append(x.amount()).append('/').append(x.amountLeft()).append('/')
                    .append(x.price()).append('/').append(x.seller()).append('/').append(escape(x.sellerName())).append('/')
                    .append(escape(x.buyers())).append('/').append(x.soldOut()).append('/').append(x.cancelled()).append('/').append(x.time())
                    .append('/').append(x.version()).append(',');
        }
        sb.append(" c=");
        for (AuctionStore.Claim x : a.claims()) {
            sb.append(x.id()).append('/').append(x.playerId()).append('/').append(x.itemId()).append('/').append(x.amount()).append('/')
                    .append(x.time()).append('/').append(x.claimTime()).append('/').append(x.claimed()).append('/')
                    .append(escape(x.explanation())).append('/').append(x.version()).append(',');
        }
        return sb.toString();
    }

    static String numbers(List<Integer> all) {
        return String.join(",", all.stream().map(String::valueOf).toList());
    }

    static String described(AuctionStore.Op op) {
        return switch (op) {
            case AuctionStore.Buy b -> "buy " + b.key() + " " + b.auction() + " " + b.buyer() + " " + escape(b.buyerName()) + " " + b.amount() + " "
                    + b.price() + " " + b.nowSec() + " " + escape(b.itemName());
            case AuctionStore.Sell x -> "sell " + x.key() + " " + x.itemId() + " " + x.amount() + " " + x.price() + " " + x.seller() + " "
                    + escape(x.sellerName()) + " " + x.time();
            case AuctionStore.Cancel x -> "cancel " + x.key() + " " + x.auction() + " " + x.amountLeft();
            case AuctionStore.Collect x -> "collect " + x.key() + " " + x.player() + " " + numbers(x.claims()) + " " + x.claimTime();
            case AuctionStore.Remove x -> "remove " + x.key() + " " + x.auction() + " " + escape(x.explanation()) + " " + x.nowSec() + " "
                    + x.version() + " " + (x.staffRequest() == null ? "-" : x.staffRequest());
            case AuctionStore.Return x -> "return " + x.key() + " " + x.player() + " " + numbers(x.itemIds()) + " " + numbers(x.amounts()) + " "
                    + x.nowSec() + " " + escape(x.explanation());
        };
    }

    /** An auction house operation with its rows: its answer, then each row's write. */
    void auction(AuctionStore.Op op, Save... saves) throws IOException {
        List<CharacterStore.ToSave> asked = new ArrayList<>();
        List<String> lines = new ArrayList<>();
        for (Save s : saves) {
            StringBuilder h = new StringBuilder();
            for (Handover x : s.handovers()) {
                h.append(h.isEmpty() ? "" : ";").append(x.pass()).append(':').append(x.pair()).append(':').append(x.giver()).append(':')
                        .append(x.taker()).append(':').append(x.item()).append(':').append(x.noted()).append(':').append(x.amount())
                        .append(':').append(escape(x.cause())).append(':').append(x.timeMs());
            }
            lines.add("save " + file(s.row()) + " " + s.release() + " " + s.periodic() + " " + s.group() + " " + s.joint() + " "
                    + (h.isEmpty() ? "-" : h));
            asked.add(new CharacterStore.ToSave(s.row(), s.release(), s.periodic(), s.group(), s.handovers(), s.joint()));
        }
        AuctionStore.Submitted submitted = store.auction(op, asked);
        StringBuilder answer = new StringBuilder();
        try {
            answer.append("ok " + shown(submitted.answer().join()));
        } catch (RuntimeException e) {
            Throwable t = e;
            while (t instanceof CompletionException && t.getCause() != null) {
                t = t.getCause();
            }
            answer.append(t instanceof AuctionStore.Refused r ? "refused " + r.why() + " " + shown(r.rows()) : kind(e));
        }
        for (CompletableFuture<Void> row : submitted.rows()) {
            try {
                row.join();
                answer.append(" | ok");
            } catch (RuntimeException e) {
                answer.append(" | ").append(kind(e));
            }
        }
        ops.add("auction " + saves.length + " " + described(op));
        ops.addAll(lines);
        ops.add("=> " + answer);
    }

    void landed(String name, long id, long key) {
        String line = "landed " + escape(name) + " " + id + " " + key;
        try {
            op(line, String.valueOf(store.auctionLanded(id, key).join()));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void tables() {
        AuctionStore.Tables t = store.loadAuctions().join();
        op("auctions", shown(new AuctionStore.Answer(t.auctions(), t.claims())));
    }

    /** The auction house: each operation, what refuses it, a session lost, and the website's requests. */
    void auctions() throws IOException {
        CharacterRow alice = login("alice", false, null);
        CharacterRow bob = login("Bob 2", false, null);
        CharacterRow carol = login("carol", false, null);
        int a = (int) alice.id();
        int b = (int) bob.id();
        int k = (int) carol.id();
        tables();
        auction(new AuctionStore.Sell(1, 81, 3, 300, a, "alice", 1_700_001_000L), save(played(alice, 40), false, false));
        auction(new AuctionStore.Sell(2, 11, 500, Integer.MAX_VALUE, a, "alice", 1_700_001_001L), save(played(alice, 41), false, false));
        auction(new AuctionStore.Sell(3, 10, 1, 1, b, "Bob 2", 1_700_001_002L), save(played(bob, 42), false, false));
        landed("alice", alice.id(), 2);
        landed("alice", alice.id(), 1);
        // A purchase with the rows of the two players its buyer's saves go with, and the hand-over one carries.
        auction(new AuctionStore.Buy(4, 1, b, "Bob 2", 1, 100, 1_700_001_100L, "rune 2-handed Sword"),
                new Save(played(bob, 43), false, false, 0, 7, List.of(handover(9, alice.id(), bob.id(), 81, 1))),
                new Save(played(alice, 44), false, false, 0, 7, List.of()));
        auction(new AuctionStore.Buy(5, 1, a, "alice", 1, 100, 1_700_001_101L, "rune 2-handed Sword"), save(played(alice, 45), false, false));
        auction(new AuctionStore.Buy(6, 1, b, "Bob 2", 5, 500, 1_700_001_102L, "rune 2-handed Sword"), save(played(bob, 46), false, false));
        auction(new AuctionStore.Buy(7, 1, b, "Bob 2", 1, 99, 1_700_001_102L, "rune 2-handed Sword"), save(played(bob, 46), false, false));
        auction(new AuctionStore.Buy(8, 9, b, "Bob 2", 1, 1, 1_700_001_103L, "nothing"), save(played(bob, 47), false, false));
        auction(new AuctionStore.Buy(9, 2, k, "carol", 7, 30_064_772, 1_700_001_104L, "Bronze Arrows"), save(played(carol, 48), false, false));
        auction(new AuctionStore.Buy(10, 1, k, "carol", 2, 200, 1_700_001_105L, "it's a 'sword'"), save(played(carol, 49), false, false));
        auction(new AuctionStore.Buy(11, 1, b, "Bob 2", 1, 100, 1_700_001_106L, "rune 2-handed Sword"), save(played(bob, 50), false, false));
        landed("Bob 2", bob.id(), 11);
        landed("Bob 2", bob.id(), 4);
        auction(new AuctionStore.Cancel(12, 2, 500), save(played(alice, 51), false, false));
        auction(new AuctionStore.Cancel(13, 2, 493), save(played(alice, 52), false, false));
        auction(new AuctionStore.Cancel(14, 2, 493), save(played(alice, 53), false, false));
        auction(new AuctionStore.Cancel(15, 77, 1), save(played(alice, 54), false, false));
        auction(new AuctionStore.Collect(16, a, List.of(1, 2), 1_700_001_200_123L), save(played(alice, 55), false, false));
        auction(new AuctionStore.Collect(17, a, List.of(3, 1), 1_700_001_201_000L), save(played(alice, 56), false, false));
        auction(new AuctionStore.Collect(18, b, List.of(3, 99), 1_700_001_202_000L), save(played(bob, 57), false, false));
        auction(new AuctionStore.Collect(19, a, List.of(), 1_700_001_203_000L), save(played(alice, 58), false, false));
        // A removal that is no player's: a transaction of its own.
        auction(new AuctionStore.Remove(20, 3, "Expired, didn't sell", 1_700_001_300L, -1, null));
        auction(new AuctionStore.Remove(21, 3, "Expired, didn't sell", 1_700_001_301L, -1, null));
        auction(new AuctionStore.Return(22, k, List.of(81, 10), List.of(1, 5), 1_700_001_400L, "No room: it's yours"),
                save(played(carol, 59), false, false));
        auction(new AuctionStore.Return(23, k, List.of(), List.of(), 1_700_001_401L, "nothing"), save(played(carol, 60), false, false));
        landed("carol", carol.id(), 23);
        landed("dave", 4, 1);
        // The website's requests: one made with its removal, one refused, whose removal then writes nothing.
        auction(new AuctionStore.Sell(24, 400, 1, 50, a, "alice", 1_700_001_500L), save(played(alice, 61), false, false));
        auction(new AuctionStore.Sell(25, 400, 2, 60, a, "alice", 1_700_001_501L), save(played(alice, 62), false, false));
        for (int i = 1; i <= 3; i++) {
            sql("INSERT INTO staff_auction_ops (request_id, realm, auction_id, version, op, issuer_name, issuer_group, status) VALUES"
                    + " ('00000000-0000-0000-0000-00000000000" + i + "', (SELECT id FROM realms WHERE name = 'world'), " + (i == 1 ? 4 : 5)
                    + ", 1, 'delete', 'a mod', 2, 'pending')");
        }
        auction(new AuctionStore.Remove(26, 4, "Removed by a mod", 1_700_001_600L, 2, "00000000-0000-0000-0000-000000000001"),
                save(played(bob, 63), false, false));
        auction(new AuctionStore.Remove(27, 4, "Removed by a mod", 1_700_001_601L, 1, "00000000-0000-0000-0000-000000000001"));
        answered("staffrefused 00000000-0000-0000-0000-000000000002 Not\\sthere", store.staffRefused("00000000-0000-0000-0000-000000000002",
                "Not there"));
        auction(new AuctionStore.Remove(28, 5, "Removed by a mod", 1_700_001_602L, 1, "00000000-0000-0000-0000-000000000002"));
        auction(new AuctionStore.Remove(29, 5, "Removed by a mod", 1_700_001_603L, 1, "00000000-0000-0000-0000-000000000003"),
                save(played(alice, 64), false, false));
        // The player's session lost: nothing written. A session lost of a player whose row goes with it: left out.
        sql("UPDATE characters SET holder = holder + 5 WHERE id = " + bob.id());
        auction(new AuctionStore.Sell(30, 12, 1, 5, b, "Bob 2", 1_700_001_700L), save(played(bob, 65), false, false),
                new Save(played(alice, 66), false, false, 0, 8, List.of()));
        auction(new AuctionStore.Sell(31, 12, 1, 5, b, "Bob 2", 1_700_001_701L), save(played(bob, 67), false, false));
        sql("UPDATE characters SET holder = holder + 5 WHERE id = " + carol.id());
        auction(new AuctionStore.Sell(32, 12, 1, 6, a, "alice", 1_700_001_702L),
                new Save(played(alice, 68), false, false, 0, 9, List.of(handover(10, carol.id(), alice.id(), 12, 1))),
                new Save(played(carol, 69), false, false, 0, 9, List.of()));
        landed("alice", alice.id(), 32);
        tables();
        saveAll(save(played(alice, 70), true, false));
    }

    // ---- hosted bots: their kept memory and the realm's reader of the bots wanted ----

    static String hex(byte[] b) {
        return java.util.HexFormat.of().formatHex(b);
    }

    /** A store of {@code base} and {@code log} in hex, what it takes made up from them so each store's differs. */
    static HostedMemory.Kept kept(String base, String log) {
        return new HostedMemory.Kept(java.util.HexFormat.of().parseHex(base), java.util.HexFormat.of().parseHex(log),
                100 + base.length() + 3L * log.length());
    }

    /** A user's memory of {@code version} and {@code bytes} in hex, what it takes made up from them as {@link #kept}'s. */
    static HostedMemory.User mem(long version, String bytes) {
        return new HostedMemory.User(version, java.util.HexFormat.of().parseHex(bytes), 200 + version + bytes.length());
    }

    static String kept(HostedMemory.Kept k) {
        return k == null ? "-" : hex(k.base()) + "." + hex(k.log()) + "." + k.kept();
    }

    static String user(HostedMemory.User u) {
        return u == null ? "-" : u.version() + "." + hex(u.bytes()) + "." + u.kept();
    }

    static String loaded(HostedMemory.Loaded l) {
        return l == null ? "none" : l.userId() + " " + kept(l.bot()) + " " + kept(l.world()) + " " + user(l.user());
    }

    static HostedMemory.Saved saved(long user, int world, HostedMemory.Kept bot, HostedMemory.Kept worldMemory, HostedMemory.User u) {
        return new HostedMemory.Saved(user, world, bot, worldMemory, u);
    }

    /** A save's memory as its line carries it. */
    static String saved(HostedMemory.Saved s) {
        return "hosted=" + s.userId() + "|" + s.world() + "|" + kept(s.bot()) + "|" + kept(s.worldMemory()) + "|" + user(s.user());
    }

    long userOf(String name) {
        long id = db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE username = ?")) {
                p.setString(1, name);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1);
                }
            }
        });
        op("userof " + escape(name), String.valueOf(id));
        return id;
    }

    void hostedMemory(long id, int world) {
        String line = "hostedmemory " + id + " " + world;
        try {
            op(line, loaded(store.hostedMemory(id, world).join()));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    HostedMemory.Loaded hostedRows(long user, long characterId, String character, int world) {
        String line = "hostedrows " + user + " " + characterId + " " + escape(character) + " " + world;
        try {
            HostedMemory.Loaded l = store.hostedMemoryRows(user, characterId, character, world).join();
            op(line, loaded(l));
            return l;
        } catch (RuntimeException e) {
            op(line, kind(e));
            return null;
        }
    }

    void hostedReplace(long user, long characterId, String character, int world, HostedMemory.Loaded was, HostedMemory.Kept k,
            HostedMemory.User u) {
        String line = "hostedreplace " + user + " " + characterId + " " + escape(character) + " " + world + " " + loaded(was) + " " + kept(k)
                + " " + user(u);
        try {
            op(line, String.valueOf(store.hostedMemoryReplace(user, characterId, character, world, was, k, u).join()));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void keepHosted(String name, String token, long unusedMs, long idleMs) {
        String line = "keephosted " + escape(name) + " " + token + " " + unusedMs + " " + idleMs;
        try {
            op(line, String.valueOf(store.keepHostedToken(name, token, unusedMs, idleMs).join()));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void keepLink(String name, String token, long unusedMs, long idleMs) {
        String line = "keeplink " + escape(name) + " " + token + " " + unusedMs + " " + idleMs;
        try {
            op(line, String.valueOf(store.keepLinkToken(name, token, unusedMs, idleMs).join()));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    /** The realm's reader of the bots wanted, its threads never started: each read of the rows run here. */
    HostedDesired desired;
    EngineLinks links;
    /** Each bot's token as the reader last held it. */
    final Map<Long, String> tokens = new HashMap<>();

    static Object field(Object of, Class<?> in, String name) throws ReflectiveOperationException {
        var f = in.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(of);
    }

    /**
     * One read of the rows, on a connection of its own after its LISTEN, as the reader's are: the tokens it minted, in
     * the order it minted them, for the other store's reader to mint the same, and what the hub was handed of each world.
     */
    @SuppressWarnings("unchecked")
    void hostedSweep() throws Exception {
        var sweep = HostedDesired.class.getDeclaredMethod("sweep", Connection.class);
        sweep.setAccessible(true);
        try (Connection c = db.dedicated("hosted bots")) {
            try (java.sql.Statement s = c.createStatement()) {
                s.execute("LISTEN fastrsc_hosted_bots");
            }
            sweep.invoke(desired, c);
        }
        Map<Long, Object> known = new TreeMap<>((Map<Long, Object>) field(desired, HostedDesired.class, "known"));
        List<String> minted = new ArrayList<>();
        Map<Long, String> now = new HashMap<>();
        for (Map.Entry<Long, Object> e : known.entrySet()) {
            var token = e.getValue().getClass().getDeclaredMethod("token");
            token.setAccessible(true);
            String t = (String) token.invoke(e.getValue());
            if (!t.equals(tokens.get(e.getKey()))) {
                minted.add(t);
            }
            now.put(e.getKey(), t);
        }
        tokens.clear();
        tokens.putAll(now);
        StringBuilder a = new StringBuilder();
        var wanted = (Map<Integer, Map<Long, EngineLinks.Wanted>>) field(links, EngineLinks.class, "wanted");
        for (var e : wanted.entrySet()) {
            for (EngineLinks.Wanted w : e.getValue().values()) {
                a.append(a.isEmpty() ? "" : " ").append(e.getKey()).append(':').append(w.id()).append('/').append(escape(w.user())).append('/')
                        .append(escape(w.character())).append('/').append(w.token()).append('/').append(w.program()).append('/')
                        .append(escape(w.ir())).append('/').append(numbers(w.mine())).append('/').append(escape(w.address()));
            }
        }
        op("hostedsweep " + (minted.isEmpty() ? "-" : String.join(",", minted)), a.isEmpty() ? "none" : a.toString());
    }

    /** A STATUS as the reader's writer writes it: for the generation the bot was handed at, none of a bot never handed. */
    @SuppressWarnings("unchecked")
    void hostedStatus(int world, long id, int state, int end, int code, String why, String notes) throws Exception {
        String line = "hostedstatus " + world + " " + id + " " + state + " " + end + " " + code + " " + escape(why) + " "
                + escape(notes);
        long[] g = ((Map<Long, long[]>) field(desired, HostedDesired.class, "generations")).get(id);
        if (g == null) {
            op(line, "false");
            return;
        }
        var written = HostedDesired.class.getDeclaredMethod("written", Connection.class, EngineLinks.Status.class, long.class, long.class);
        written.setAccessible(true);
        db.idempotent(c -> {
            try {
                written.invoke(null, c, new EngineLinks.Status(world, id, state, end, code, why, notes), g[0], 300_000L);
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
            return null;
        });
        op(line, "true");
    }

    /**
     * Hosted bots (docs/hosted-engine.md §10, §12.3): their memory written with periodic and final saves, a durable one
     * writing none, a lost session none, several saves of one character merged, read back as a login and as the
     * website's rows read it, and replaced over what was read; hosted tokens kept; and the realm's reader's reads of
     * the bots wanted and its writes of their statuses.
     */
    @SuppressWarnings("unchecked")
    void hosted() throws Exception {
        long user = userOf("alice");
        long other = userOf("erin");
        sql("UPDATE accounts SET user_id = " + user + " WHERE username = 'dave'");
        CharacterRow alice = login("alice", false, null);
        CharacterRow dave = login("dave", false, null);
        CharacterRow erin = claimed.get("erin");
        hostedMemory(alice.id(), 1);
        saveAll(new Save(played(alice, 80), false, true, 0, 0, List.of(), saved(user, 1, kept("010203", ""), kept("09", "08"), mem(5, "0707"))));
        saveAll(save(played(alice, 81), false, false));
        hostedMemory(alice.id(), 1);
        saveAll(new Save(played(alice, 82), false, true, 0, 0, List.of(), saved(user, 1, kept("0a", "0b"), null, mem(6, "06"))),
                new Save(played(alice, 83), false, true, 0, 0, List.of(), saved(user, 1, null, kept("0c", ""), null)));
        hostedMemory(alice.id(), 1);
        saveAll(new Save(played(alice, 84), false, false, 1, 0, List.of(), saved(user, 1, kept("", "11"), null, mem(8, "08"))),
                new Save(played(dave, 85), false, false, 1, 0, List.of(), saved(user, 1, kept("d0", ""), kept("d1", "d2"), mem(7, "07"))),
                new Save(played(alice, 86), false, false, 1, 0, List.of(), saved(user, 1, null, kept("0d", "0e"), null)));
        hostedMemory(alice.id(), 1);
        hostedMemory(dave.id(), 1);
        hostedMemory(alice.id(), 2);
        hostedMemory(99_999, 1);
        sql("UPDATE characters SET holder = holder + 5 WHERE id = " + erin.id());
        saveAll(new Save(played(erin, 87), false, false, 0, 0, List.of(), saved(other, 1, kept("e0", ""), kept("e1", ""), mem(3, "03"))),
                new Save(played(alice, 88), false, false, 0, 0, List.of(), saved(user, 2, null, kept("20", "21"), null)));
        saveAll(new Save(played(dave, 89), true, false, 0, 0, List.of(), saved(user, 1, kept("f0", "f1"), null, null)));
        hostedMemory(erin.id(), 1);
        hostedMemory(dave.id(), 2);

        HostedMemory.Loaded bot = hostedRows(user, alice.id(), "alice", 1);
        hostedRows(user, 0, "nobody", 1);
        hostedRows(user, 0, "nobody", 0);
        hostedRows(other, alice.id(), "alice", 2);
        hostedReplace(user, alice.id(), "alice", 0, new HostedMemory.Loaded(user, kept("ff", ""), bot.world(), bot.user()), kept("aa", ""),
                HostedMemory.User.NONE);
        hostedReplace(user, alice.id(), "alice", 0, bot, kept("aa", "bb"), HostedMemory.User.NONE);
        hostedRows(user, alice.id(), "alice", 0);
        HostedMemory.Loaded none = hostedRows(other, erin.id(), "erin", 0);
        hostedReplace(other, erin.id(), "erin", 0, none, kept("ee", ""), HostedMemory.User.NONE);
        hostedReplace(other, erin.id(), "erin", 0, none, kept("ef", ""), HostedMemory.User.NONE);
        HostedMemory.Loaded w1 = hostedRows(user, 0, "nobody", 1);
        hostedReplace(user, 0, "nobody", 1, new HostedMemory.Loaded(user, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, w1.user()),
                kept("c0", ""), HostedMemory.User.NONE);
        hostedReplace(user, 0, "nobody", 1, w1, kept("c1", "c2"), HostedMemory.User.NONE);
        HostedMemory.Loaded w3 = hostedRows(user, 0, "nobody", 3);
        hostedReplace(user, 0, "nobody", 3, w3, kept("33", ""), HostedMemory.User.NONE);
        HostedMemory.Loaded u = hostedRows(user, 0, "nobody", 0);
        hostedReplace(user, 0, "nobody", 0, new HostedMemory.Loaded(user, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY,
                mem(u.user().version() + 1, "")), HostedMemory.Kept.EMPTY, mem(99, "99"));
        hostedReplace(user, 0, "nobody", 0, u, HostedMemory.Kept.EMPTY, mem(u.user().version() + 1, "9a"));
        HostedMemory.Loaded first = hostedRows(other, 0, "nobody", 0);
        hostedReplace(other, 0, "nobody", 0, first, HostedMemory.Kept.EMPTY, mem(1, "01"));
        hostedReplace(other, 0, "nobody", 0, first, HostedMemory.Kept.EMPTY, mem(2, "02"));
        hostedRows(other, 0, "nobody", 0);

        keepHosted("dave", "HostedTokenOfDave000", 1_000, 2_000);
        keepHosted("nobody", "HostedTokenOfNobody0", 1_000, 2_000);
        keepHosted("dave", "HostedTokenOfDave000", 1_000, 2_000);
        keepLink("Dave", "LinkTokenOfDave00000", 1_000, 2_000);
        keepLink("nobody", "LinkTokenOfNobody000", 1_000, 2_000);

        long bob = claimed.get("Bob 2").id();
        long carol = claimed.get("carol").id();
        int api = fastrsc.backbone.admin.HostedBots.API;
        sql("INSERT INTO hosted_bots (character_id, user_id, realm, world, entry, files, ir, ir_sha256, interests, desired, api, sources,"
                + " address) SELECT c.id, a.user_id, c.realm, w.world, 'main.ts', '{}'::jsonb, w.ir, sha256(convert_to(w.ir, 'UTF8')), 0,"
                + " w.desired, w.api, '{}'::jsonb, w.address FROM (VALUES ('Bob 2', 2, 'ir one', 'running', " + api + ", '5.6.7.8'),"
                + " ('carol', 1, 'ir one', 'stopped', " + api + ", ''), ('dave', 1, 'ir one', 'running', " + api + ", '2001:db8::1'),"
                + " ('alice', 1, 'ir two', 'running', " + (api - 1) + ", ''), ('erin', 3, 'ir two \u00e9', 'running', " + api + ", ''))"
                + " w(name, world, ir, desired, api, address) JOIN accounts a ON a.username = w.name JOIN characters c ON c.account_id = a.id");
        links = new EngineLinks(line -> {});
        var worlds = (Map<Integer, Object>) field(links, EngineLinks.class, "worlds");
        for (int w : new int[] {1, 2, 17}) {
            worlds.put(w, null);
        }
        var make = HostedDesired.class.getDeclaredConstructor(Database.class, short.class, EngineLinks.class,
                java.util.function.Consumer.class);
        make.setAccessible(true);
        desired = make.newInstance(db, node.realmId(), links, (java.util.function.Consumer<String>) line -> {});
        hostedSweep();
        sql("UPDATE hosted_bots SET generation = generation + 1 WHERE character_id = " + dave.id());
        sql("UPDATE hosted_bots SET world = 1 WHERE character_id = " + erin.id());
        hostedSweep();
        hostedSweep();
        sql("UPDATE hosted_bots SET desired = 'stopped' WHERE character_id = " + bob);
        hostedSweep();
        String noted = "{\"md\":true,\"lines\":[{\"parts\":[\"Killed \",\"\"],\"v\":[3]}]}";
        hostedStatus(1, dave.id(), 1, 0, 0, "", noted);
        hostedStatus(2, bob, 3, 2, 9, "the world stopped", null);
        hostedStatus(1, carol, 3, 1, 4, "never handed", noted);
        hostedStatus(1, erin.id(), 2, 0, 0, "x".repeat(999) + "\ud83d\ude00 cut", noted);
        hostedStatus(1, dave.id(), 3, 2, 1, "logged out", null);
        hostedStatus(1, dave.id(), 3, 1, 3, "refused", noted);
        hostedStatus(1, erin.id(), 2, 0, 0, "tick 7: the route goes through a door", null);
        hostedStatus(2, bob, 3, 2, 1, "logged out", "{\"md\":false,\"lines\":[{\"text\":\"\u00e9\"}]}");
    }

    static String shown(ClanTables.ClanRow r) {
        StringBuilder members = new StringBuilder();
        for (ClanTables.MemberRow m : r.members()) {
            members.append(members.isEmpty() ? "" : ";").append(escape(m.username())).append(':').append(m.rank()).append(':')
                    .append(m.kills()).append(':').append(m.deaths());
        }
        return r.id() + " " + escape(r.name()) + " " + escape(r.tag()) + " " + escape(r.leader()) + " " + r.kickSetting() + " "
                + r.inviteSetting() + " " + r.allowSearchJoin() + " " + r.clanPoints() + " " + (members.isEmpty() ? "-" : members);
    }

    static ClanTables.ClanRow clan(int id, String name, String tag, String leader, int kick, int invite, int search, int points,
            ClanTables.MemberRow... members) {
        return new ClanTables.ClanRow(id, name, tag, leader, kick, invite, search, points, List.of(members));
    }

    static ClanTables.MemberRow member(String username, int rank, int kills, int deaths) {
        return new ClanTables.MemberRow(username, rank, kills, deaths);
    }

    void loadClans(PgClanTables tables) {
        ClanTables.Loaded loaded = tables.loadClans().join();
        StringBuilder all = new StringBuilder("next " + loaded.nextId());
        for (ClanTables.ClanRow r : loaded.clans()) {
            all.append(" | ").append(shown(r));
        }
        op("clans", all.toString());
    }

    /** The clans' record: a world on its own's, read and written at upstream's moments. */
    /** The five recovery questions and answers {@code security} keeps, the answers as hashes. */
    static final List<String> QUESTIONS = List.of("first pet", "mother's \u00e9 name", "town", "school", "car");
    static final List<String> ANSWERS = List.of("$2a$10$a", "$2a$10$b", "$2a$10$c", "$2a$10$d", "$2a$10$e");

    static String shown(CharacterStore.Recovery r) {
        return String.join(",", r.questions().stream().map(StoreParity::escape).toList()) + " "
                + String.join(",", r.answers().stream().map(StoreParity::escape).toList()) + " " + r.dateSet() + " " + escape(r.ipSet())
                + " " + escape(r.previous()) + " " + escape(r.earlier());
    }

    static String shown(CharacterStore.ContactDetails d) {
        return escape(d.fullName()) + " " + escape(d.zipCode()) + " " + escape(d.country()) + " " + escape(d.email()) + " "
                + d.dateModified() + " " + escape(d.ip());
    }

    void recovery(String name, boolean pending) {
        String line = "recovery " + escape(name) + " " + pending;
        try {
            op(line, store.recovery(name, pending).join().map(StoreParity::shown).orElse("none"));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void contact(String name) {
        String line = "contact " + escape(name);
        try {
            op(line, store.contactDetails(name).join().map(StoreParity::shown).orElse("none"));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void forRecovery(String name) {
        String line = "forrecovery " + escape(name);
        try {
            op(line, store.forRecovery(name).join().map(f -> escape(f.data().password()) + " " + escape(f.data().salt()) + " "
                    + f.data().banned() + " " + f.online() + " " + f.recovery().map(StoreParity::shown).orElse("none")).orElse("none"));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    void securityChanges(String name) {
        String line = "securitychanges " + escape(name);
        try {
            op(line, String.join(";", store.securityChanges(name).join().stream()
                    .map(c -> escape(c.event()) + " " + c.timeSec() + " " + escape(c.ip()) + " " + escape(c.message())).toList()));
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    /**
     * An account's security rows (Logins' security settings and recovery): its contact details set then updated, its
     * recovery questions set, a pending change of them made and cancelled, its security changes and a recovery attempt kept,
     * what a recovery attempt reads, its password changed with the one before kept and without; each read where it holds
     * nothing first, and each call for an account there is none of.
     */
    void security() {
        recovery("erin", false);
        recovery("erin", true);
        contact("erin");
        forRecovery("erin");
        answered("putcontact erin true", store.putContactDetails("erin", new CharacterStore.ContactDetails("Erin E", "1234 AB", "NL",
                "erin@example.org", 1_700_100_000L, "10.0.0.2"), true));
        contact("ERIN");
        answered("putcontact erin false", store.putContactDetails("erin", new CharacterStore.ContactDetails("Erin F", "", "BE", "", 1_700_100_500L,
                "10.0.0.3"), false));
        contact("erin");
        answered("addrecovery erin false 1700100100 10.0.0.2", store.addRecovery("erin", new CharacterStore.Recovery(QUESTIONS, ANSWERS,
                1_700_100_100L, "10.0.0.2", null, null), false));
        recovery("erin", false);
        recovery("erin", true);
        forRecovery("Erin");
        answered("addrecovery erin true 1700100200 10.0.0.4", store.addRecovery("erin", new CharacterStore.Recovery(QUESTIONS, ANSWERS,
                1_700_100_200L, "10.0.0.4", null, null), true));
        recovery("erin", true);
        answered("cancelrecovery erin", store.cancelRecoveryChange("erin"));
        recovery("erin", true);
        answered("securitychange erin", store.addSecurityChange("erin", new CharacterStore.SecurityChange(
                CharacterStore.SecurityChange.CONTACT, 1_700_100_300L, "10.0.0.2", "")));
        answered("securitychange erin", store.addSecurityChange("erin", new CharacterStore.SecurityChange(
                CharacterStore.SecurityChange.RECOVERY, 1_700_100_301L, "10.0.0.2", "Added questions/answers {erin}")));
        securityChanges("erin");
        answered("recoveryattempt erin", store.addRecoveryAttempt("erin", 1_700_100_400L, "10.0.0.5"));
        answered("changepassword erin previous", store.changePassword("erin", "$2a$10$newhash", "$2a$10$oldhash"));
        answered("changepassword erin none", store.changePassword("erin", "$2a$10$newer", null));
        recovery("erin", false);
        forRecovery("erin");
        recovery("nobody", false);
        contact("nobody");
        forRecovery("nobody");
        securityChanges("nobody");
        answered("cancelrecovery nobody", store.cancelRecoveryChange("nobody"));
        answered("recoveryattempt nobody", store.addRecoveryAttempt("nobody", 1, "x"));
        answered("changepassword nobody none", store.changePassword("nobody", "h", null));
    }

    void clans() {
        try (PgClanTables tables = new PgClanTables(db, "parity")) {
            loadClans(tables);
            ClanTables.ClanRow reds = clan(1, "The Reds", "RED", "alice", 9, 9, 9, 9, member("alice", 1, 5, 6));
            answered("clancreate " + shown(reds), tables.createClan(reds));
            ClanTables.ClanRow blues = clan(3, "blue_%", "B", "Bob 2", 0, 0, 0, 0, member("Bob 2", 1, 0, 0), member("erin", 0, 0, 0));
            answered("clancreate " + shown(blues), tables.createClan(blues));
            loadClans(tables);
            reds = clan(1, "The Reds", "Red", "carol", 2, 0, 1, 7, member("alice", 2, 3, 4), member("carol", 1, 1, 2),
                    member("DAVE", 0, 0, 0));
            answered("clansave " + shown(reds), tables.saveClan(reds));
            answered("clanrank carol 2", tables.updateRank("carol", 2));
            answered("clanrank CAROL 3", tables.updateRank("CAROL", 3));
            answered("clanrank Bob_2 4", tables.updateRank("Bob_2", 4));
            answered("clanrank %a% 5", tables.updateRank("%a%", 5));
            answered("clanrank nobody 6", tables.updateRank("nobody", 6));
            ClanTables.ClanRow bad = clan(1, "The Reds", "Red", "carol", 2, 0, 1, 7, member("alice", 2, 3, 4), member("nobody", 0, 0, 0));
            answered("clansave " + shown(bad), tables.saveClan(bad));
            ClanTables.ClanRow taken = clan(3, "again", "A", "alice", 0, 0, 0, 0, member("alice", 1, 0, 0));
            answered("clancreate " + shown(taken), tables.createClan(taken));
            loadClans(tables);
            answered("clandelete 3", tables.deleteClan(3));
            answered("clandelete 9", tables.deleteClan(9));
            ClanTables.ClanRow odd = clan(2, "\u00dcber \u0130\u017f", "\u00dcB", "erin", 0, 0, 0, 0, member("erin", 1, 0, 0));
            answered("clancreate " + shown(odd), tables.createClan(odd));
            blues = clan(3, "blue", "B", null, 1, 1, 1, 1);
            answered("clansave " + shown(blues), tables.saveClan(blues));
            ClanTables.ClanRow next = clan(4, "Greens", "G", "Bob 2", 0, 0, 0, 0, member("Bob 2", 1, 0, 0));
            answered("clancreate " + shown(next), tables.createClan(next));
            loadClans(tables);
        }
    }

    /** Every lazy save's durability, each known by now: a save that waited for the log has committed since. */
    void durables() {
        StringBuilder answer = new StringBuilder();
        for (CompletableFuture<Void> d : lazy) {
            String durable;
            if (!d.isDone()) {
                durable = "pending";
            } else {
                try {
                    d.join();
                    durable = "ok";
                } catch (RuntimeException e) {
                    durable = kind(e);
                }
            }
            answer.append(answer.isEmpty() ? "" : " ").append(durable);
        }
        lazy.clear();
        op("durables", answer.toString());
    }

    void answered(String line, CompletableFuture<Void> f) {
        try {
            f.join();
            op(line, "ok");
        } catch (RuntimeException e) {
            op(line, kind(e));
        }
    }

    /** An account change of a play's own ("in play"): its outcome, and the state before and after it. */
    void account(String name, Integer rank, CharacterStore.FlagChange... flags) {
        StringBuilder line = new StringBuilder("account ").append(name).append(' ').append(rank == null ? "-" : rank.toString());
        for (CharacterStore.FlagChange f : flags) {
            line.append(' ').append(f.flag().key).append('=').append(f.value()).append(':').append(f.mode()).append(':').append(f.expected());
        }
        try {
            CharacterStore.ChangeOutcome o = store.changeAccount(new CharacterStore.AccountChange(name, rank, null, List.of(flags), false,
                    null, "in play", null, null), null).join();
            op(line.toString(), o.changed() + " " + state(o.before()) + " " + state(o.state()) + " " + o.heldBy() + " " + o.heldCharacter());
        } catch (RuntimeException e) {
            op(line.toString(), kind(e));
        }
    }

    private static fastrsc.server.persist.StaffEditDone done(int n, int attempt, String line) {
        return new fastrsc.server.persist.StaffEditDone("00000000-0000-0000-0000-0000000000" + n, attempt, "{\"fatigue\":0}",
                "{\"fatigue\":" + n + "}", line);
    }

    void notMade(int n, int attempt, String line) {
        String id = "00000000-0000-0000-0000-0000000000" + n;
        answered("notmade " + id + " " + attempt + " " + (line == null ? "-" : escape(line)), store.staffEditNotMade(id, attempt, line));
    }

    private static String state(CharacterStore.AccountState s) {
        return s == null ? "-" : s.id() + "," + s.username() + "," + s.formerName() + "," + s.rank() + "," + s.version() + "," + s.banned() + ","
                + s.flags().muteExpires() + "," + s.flags().globalMute() + "," + s.flags().shadowMute() + "," + s.flags().mapHidden();
    }

    void sql(String statement) {
        int n = db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement(statement)) {
                return p.executeUpdate();
            }
        });
        op("sql " + statement, "updated " + n);
    }

    void beat() {
        node.heartbeat();
        lanesRead();
        // The login lane has run what the beat queued once it answers this.
        store.tokenKind(new byte[32]).join();
        op("beat", "ok");
    }

    /**
     * Returns once no lane has a reading of the log queued or running: the beat queues one on each lane with lazy
     * commits waiting, whose statement would otherwise fall anywhere among the script's next ones.
     */
    void lanesRead() {
        try {
            var lanes = PgCharacterStore.class.getDeclaredField("lanes");
            lanes.setAccessible(true);
            for (Object lane : (Object[]) lanes.get(store)) {
                var reading = lane.getClass().getDeclaredField("reading");
                reading.setAccessible(true);
                var flag = (java.util.concurrent.atomic.AtomicBoolean) reading.get(lane);
                while (flag.get()) {
                    Thread.sleep(1);
                }
            }
        } catch (ReflectiveOperationException | InterruptedException e) {
            throw new IllegalStateException(e);
        }
    }

    void reopen() {
        store.close();
        store = open();
        op("reopen", "ok");
    }

    static CharacterRow with(CharacterRow r, int x, int y, long lastLogin, String lastIp, int fatigue, int combatStyle, int questPoints,
            int[] level, int[] max, long[] xp, List<CharacterRow.Slot> inv, List<CharacterRow.Slot> eq, List<CharacterRow.Slot> bank,
            Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills, CharacterRow.Appearance appearance,
            CharacterRow.Counts counts, CharacterRow.Settings settings, CharacterRow.IronMan ironMan, List<CharacterRow.Friend> friends,
            List<CharacterRow.Ignore> ignores, List<CharacterRow.Preset> presets, long[] expCaps) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), x, y, r.createdAt(), lastLogin, lastIp, fatigue,
                combatStyle, questPoints, level, max, xp, inv, eq, bank, cache, quests, kills, appearance, counts, settings, ironMan,
                friends, ignores, presets, expCaps, r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
    }

    /** {@code row} after some play, by {@code seed}: every container, every cache type, quests, kills, socials, presets. */
    static CharacterRow played(CharacterRow row, int seed) {
        int[] level = row.level().clone();
        int[] max = row.maxLevel().clone();
        long[] xp = row.xp().clone();
        level[0] = 5 + seed;
        max[0] = 6 + seed;
        xp[0] = 1_552 + seed;
        level[3] = 9;
        xp[5] = 0xFFFF_FFFFL * (1 + seed % 3);
        List<CharacterRow.Slot> inv = new ArrayList<>();
        for (int i = 0; i < 5 + seed % 4; i++) {
            // An item taken out offline leaves its place empty: every third place of some seeds.
            if (seed % 2 == 1 && i % 3 == 1) {
                continue;
            }
            inv.add(new CharacterRow.Slot(i, 10 + i + seed, 1 + i * seed, i == 2, i == 0 && seed % 3 == 0));
        }
        List<CharacterRow.Slot> eq = seed % 4 == 0 ? List.of()
                : seed % 4 == 1 ? List.of(new CharacterRow.Slot(4, 81, 1, false, true))
                : List.of(new CharacterRow.Slot(4, 81, 1, false, true), new CharacterRow.Slot(11, 1000 + seed, 250, false, seed % 4 == 2));
        List<CharacterRow.Slot> bank = new ArrayList<>();
        for (int i = 0; i < 3 * seed; i++) {
            bank.add(new CharacterRow.Slot(i, 100 + i, 1_000 + i * seed, i % 7 == 3, seed % 5 == 2 && i == 1));
        }
        Map<String, Object> cache = new TreeMap<>(row.cache());
        cache.put("tutorial", seed);
        cache.put("last_spell_cast", 123_456_789_000L + seed);
        cache.put("setting_block_global_friend", seed % 2 == 0);
        cache.put("death_location", "x" + seed);
        if (seed % 3 == 0) {
            cache.put("odd {\"text\"}, NULL \\ 'q' \u00e9\u4e2d", "");
            cache.put("Zed", "a,b {c} \"d\" \\e NULL null");
            cache.remove("tutorial");
        }
        if (seed % 3 == 1) {
            cache.put("global_mute", -1L);
            cache.put("\ud83d\ude00", "\ud83d\ude00 \t tab");
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        quests.put(7, 3);
        quests.put(2, -1);
        if (seed % 2 == 0) {
            quests.put(15, 1 + seed);
        }
        Map<Integer, Integer> kills = new LinkedHashMap<>();
        kills.put(11, 4);
        kills.put(3, 1 + seed);
        List<CharacterRow.Friend> friends = new ArrayList<>();
        List<CharacterRow.Ignore> ignores = new ArrayList<>();
        switch (seed % 4) {
            case 0 -> {
                friends.add(new CharacterRow.Friend(1234L, "Someone", ""));
                friends.add(new CharacterRow.Friend(99L, "Other", "Formerly"));
                ignores.add(new CharacterRow.Ignore(555L, 0L));
                ignores.add(new CharacterRow.Ignore(555L, 0L));
            }
            case 1 -> {
                friends.add(new CharacterRow.Friend(99L, "Other", ""));
                friends.add(new CharacterRow.Friend(77L, "New One", ""));
                friends.add(new CharacterRow.Friend(1234L, "Someone", ""));
                ignores.add(new CharacterRow.Ignore(555L, 0L));
                ignores.add(new CharacterRow.Ignore(42L, 41L));
                ignores.add(new CharacterRow.Ignore(555L, 9L));
            }
            case 2 -> {
                friends.add(new CharacterRow.Friend(77L, "New One", "Old One"));
                ignores.add(new CharacterRow.Ignore(42L, 41L));
                ignores.add(new CharacterRow.Ignore(8L, 0L));
                ignores.add(new CharacterRow.Ignore(555L, 0L));
            }
            default -> {
                // Five friends new at once, and a name twice: the batch of their inserts is rewritten in two statements.
                for (int i = 0; i < 6; i++) {
                    friends.add(new CharacterRow.Friend(2000L + i % 5, "Friend " + i, i == 3 ? "Was" : ""));
                }
                ignores.add(new CharacterRow.Ignore(8L, 0L));
                ignores.add(new CharacterRow.Ignore(8L, 7L));
                ignores.add(new CharacterRow.Ignore(555L, 0L));
                ignores.add(new CharacterRow.Ignore(8L, 0L));
            }
        }
        List<CharacterRow.Preset> presets = seed % 5 == 4 ? null
                : seed % 2 == 0 ? List.of(CharacterRow.Preset.EMPTY, new CharacterRow.Preset(
                        List.of(new CharacterRow.Slot(0, 10, 500 + seed, false, false), new CharacterRow.Slot(3, 546, 2, true, false)),
                        List.of(new CharacterRow.Slot(4, 81, 1, false, false))))
                : List.of(new CharacterRow.Preset(List.of(new CharacterRow.Slot(1, 20, seed, false, false)), List.of()),
                        CharacterRow.Preset.EMPTY);
        long[] caps = seed % 3 == 0 ? null : new long[18];
        if (caps != null && seed % 3 == 2) {
            caps[2] = 1_700_000_000L + seed;
        }
        return with(row, 120 + seed, 640 - seed, 5_000 + seed, "10.1.1." + seed, 7_500 * seed, seed % 4, 4 + seed, level, max, xp, inv, eq,
                bank, cache, quests, kills, new CharacterRow.Appearance(3 + seed % 2, 9, 15, 1, 2, 5, seed % 2 == 0),
                new CharacterRow.Counts(1, 2, 30 + seed), new CharacterRow.Settings(seed % 2, 2, 0, seed % 3, false, true, seed % 2 == 1),
                seed % 3 == 0 ? null : new CharacterRow.IronMan(1, seed % 2, 0), friends, ignores, presets, caps);
    }

    static Handover handover(long pass, long giver, long taker, int item, long amount) {
        return new Handover(pass, pass * 10 + item, giver, taker, item, item % 2 == 0, amount, "trade", 1_780_000_000_123L + pass);
    }

    /** A value of a game log row as the script carries it: its type's letter and its text. */
    static String logValue(Object v) {
        return switch (v) {
            case null -> "n";
            case Integer i -> "i" + i;
            case Long l -> "l" + l;
            case Boolean f -> "b" + f;
            default -> "s" + escape(String.valueOf(v));
        };
    }

    /** The store's game log sink given {@code rows} as one batch. */
    void gameLogs(fastrsc.server.persist.GameLogRow... rows) {
        List<String> lines = new ArrayList<>();
        for (fastrsc.server.persist.GameLogRow r : rows) {
            StringBuilder line = new StringBuilder(r.table().name).append(' ').append(r.time()).append(' ').append(r.actor()).append(' ')
                    .append(r.target());
            for (Object v : r.values()) {
                line.append(' ').append(logValue(v));
            }
            lines.add(line.toString());
        }
        String answer;
        try {
            store.gameLogs().write(List.of(rows));
            answer = "ok";
        } catch (Exception e) {
            answer = kind(e);
        }
        ops.add("gamelogs " + rows.length);
        ops.addAll(lines);
        ops.add("=> " + answer);
    }

    static fastrsc.server.persist.GameLogRow log(fastrsc.server.persist.GameLogRow.Table table, long time, long actor, long target,
            Object... values) {
        return fastrsc.server.persist.GameLogRow.of(table, time, actor, target, values);
    }

    void seed() throws Exception {
        Files.createDirectories(out);
        Database.Config server = config(host, "postgres", user, "fastrsc parity");
        Database.Config scratch = Database.scratch(server, "jparity");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        db = Database.open(scratch);
        Deployment deployment = new Deployment(db, new NoBus(Endpoint.Mode.STEPPED), Duration.ofDays(1), Duration.ofDays(1));
        deployment.defineRealm("world");
        node = deployment.register(1, "parity", "world", true);
        store = open();

        create("alice", "$2a$10$abcdefghijklmnopqrstuv", "127.0.0.1", 1_700_000_000L);
        create("Bob 2", "plain pass \u00e9", "10.0.0.2", 1_700_000_100L);
        create("carol", "", "10.0.0.2", 1_700_000_200L);
        create("dave", "pw", "::1", 1_700_000_300L);
        create("ALICE", "other", "10.0.0.9", 1_700_000_400L);
        create("erin", "pw", "10.0.0.2", 1_700_000_500L);
        load("alice");
        load("nobody");
        op("usernames", String.join(",", store.usernames().join().stream().map(StoreParity::escape).toList()));
        StringBuilder accounts = new StringBuilder();
        for (var a : store.accounts().join()) {
            accounts.append(accounts.isEmpty() ? "" : ",").append(escape(a.username())).append('/').append(escape(a.formerName()))
                    .append('/').append(a.groupId());
        }
        op("accounts", accounts.toString());
        op("registered 10.0.0.2 1700000150", String.valueOf(store.registeredSince("10.0.0.2", 1_700_000_150L).join()));
        var data = store.loginData("BOB 2").join().orElseThrow();
        op("logindata BOB\\s2", escape(data.password()) + " " + escape(data.salt()) + " " + data.banned());

        // A first login, its stamp, an autosave that does not wait for the log, a beat, and a save that does.
        CharacterRow alice = login("alice", false, null);
        op("epoch alice", String.valueOf(store.epochOf(Logins.usernameToHash("alice"))));
        answered("stamp alice 5000 10.9.9.9", store.stampLogin(alice.id(), 5_000, "10.9.9.9"));
        saveAll(save(played(alice, 1), false, true));
        beat();
        saveAll(save(played(alice, 2), false, false));
        durables();
        answered("maxskill alice 3 42", store.saveMaxSkill(alice.id(), 3, 42));
        answered("maxskill alice 99 1", store.saveMaxSkill(alice.id(), 99, 1));
        // A play's own account changes (AccountPlay): a rank, the user's keys set, then each mode of a key's write, and no
        // such account.
        account("alice", 10);
        account("alice", null, new CharacterStore.FlagChange(CharacterStore.Flag.MUTE_EXPIRES, 1_700_009_000_000L, CharacterStore.FlagMode.SET),
                new CharacterStore.FlagChange(CharacterStore.Flag.SHADOW_MUTE, true, CharacterStore.FlagMode.SET),
                new CharacterStore.FlagChange(CharacterStore.Flag.MAP_HIDDEN, true, CharacterStore.FlagMode.SET));
        account("ALICE", 0, new CharacterStore.FlagChange(CharacterStore.Flag.MUTE_EXPIRES, null, CharacterStore.FlagMode.SET),
                new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 0L, CharacterStore.FlagMode.UPDATE),
                new CharacterStore.FlagChange(CharacterStore.Flag.SHADOW_MUTE, false, CharacterStore.FlagMode.SET_IF, true),
                new CharacterStore.FlagChange(CharacterStore.Flag.MAP_HIDDEN, null, CharacterStore.FlagMode.SET_IF, false));
        account("nobody", 3);
        // The staff edits (docs/staff-edits.md §4): the ones a save carries marked made with their staff rows while they are
        // open, each once, an applied one left as it is; and the ones a world did not make, answered while pending at the
        // attempt posted.
        String edits = "INSERT INTO staff_edits (request_id, character_id, account_id, issuer_name, issuer_group, op, status, world, epoch,"
                + " attempt) SELECT ('00000000-0000-0000-0000-0000000000' || n)::uuid, c.id, c.account_id, 'Staff', 1,"
                + " '{\"kind\":\"fatigue\",\"percent\":5}'::jsonb, CASE n WHEN 13 THEN 'missed' WHEN 14 THEN 'applied' ELSE 'pending' END, 1,"
                + " 1, CASE n WHEN 12 THEN 2 ELSE 1 END FROM characters c, generate_series(11, 16) n WHERE c.id = " + alice.id();
        sql(edits);
        riding = List.of(done(11, 1, "made 11"), done(13, 1, "made 13"), done(14, 1, "made 14"), done(11, 1, "made 11 again"),
                done(99, 1, "no such edit"));
        saveAll(save(played(alice, 90), false, true));
        riding = List.of(done(11, 1, "made 11"));
        saveAll(save(played(alice, 91), false, false));
        notMade(12, 1, "the wrong attempt");
        notMade(12, 2, null);
        notMade(12, 2, "no longer pending");
        notMade(15, 1, "the player is busy");
        notMade(16, 1, null);
        notMade(98, 1, "no such edit");
        CharacterRow cached = played(alice, 3);
        answered("cache alice " + file(cached), store.saveCache(alice.id(), cached.cache()));
        // The game log: lossy rows alone, a chunk a kind and day, across midnight; then records, with what a column's
        // type is not and text Postgres cannot hold.
        {
            long day = 1_700_006_400L;
            gameLogs(log(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, day - 2, alice.id(), 0, "alice", "hello \"there\" \\ \u00e9"),
                    log(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, day - 2, alice.id(), 0, "alice picked up Coins x5 at (1, 2)"),
                    log(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, day - 1, 0, 0, "Global$", "a\0b\tc\u0001"),
                    log(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, day, alice.id(), 0, "alice", null),
                    log(fastrsc.server.persist.GameLogRow.Table.PRIVATE_MESSAGE_LOGS, day, alice.id(), 0, "alice", "psst", "nobody"),
                    log(fastrsc.server.persist.GameLogRow.Table.PRIVATE_MESSAGE_LOGS, day + 1, alice.id(), alice.id(), "alice", "self", "alice"),
                    log(fastrsc.server.persist.GameLogRow.Table.TRADE_LOGS, day + 1, alice.id(), alice.id(), "alice", "alice", "10:5,", "", "10.0.0.1",
                            null),
                    log(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, day + 2, 0, 0, "erin", "has done a thing"),
                    log(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, day + 2, alice.id(), 0, "alice", "another"),
                    log(fastrsc.server.persist.GameLogRow.Table.DROPLOGS, day + 3, alice.id(), 0, 10, alice.id(), 5L, 19),
                    log(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, -5, 0, 0, "before the epoch"));
            gameLogs(log(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, day, 0, 0, "a lone line"));
            gameLogs(log(fastrsc.server.persist.GameLogRow.Table.STAFF_LOGS, day, alice.id(), alice.id(), "alice", 3, "alice", 1, 2, 3, 4,
                            "10.0.0.1", null, "extra \0"),
                    log(fastrsc.server.persist.GameLogRow.Table.STAFF_LOGS, day, 0, 0, null, null, "ghost", 1, 2, -1, -1, "", "", ""),
                    log(fastrsc.server.persist.GameLogRow.Table.STAFF_COMMANDS, day + 1, alice.id(), 0, "alice", 1, "kick", "bob now", "bob", 5, 6,
                            true, "done"),
                    log(fastrsc.server.persist.GameLogRow.Table.GAME_REPORTS, day + 2, alice.id(), 0, "alice", "Bob 2", 6, "[..] Bob 2: hi\n", 100,
                            200, -1, -1, true, false),
                    log(fastrsc.server.persist.GameLogRow.Table.GAME_REPORTS, day + 2, 0, alice.id(), null, null, " 7 ", null, 5L, "x", null,
                            1L << 40, 1, "TRUE"),
                    log(fastrsc.server.persist.GameLogRow.Table.GAME_REPORTS, day + 3, alice.id(), alice.id(), "a", "b", null, "", "12", true, 3,
                            4, null, 0L),
                    log(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, day + 3, alice.id(), 0, "alice", "beside records"));
        }
        // A second login of a name held here is refused.
        login("alice", false, null);
        load("alice");

        // Two more logged in; a group's saves with what one took from the other, then the same hand-over asked again.
        CharacterRow bob = login("Bob 2", false, null);
        CharacterRow carol = login("carol", true, null);
        Handover h1 = handover(1, alice.id(), bob.id(), 10, 500);
        Handover h2 = handover(1, bob.id(), alice.id(), 81, 1);
        saveAll(new Save(played(alice, 4), false, false, 1, 7, List.of(h2)), new Save(played(bob, 4), false, true, 1, 7, List.of(h1)),
                save(played(carol, 7), false, true));
        saveAll(new Save(played(bob, 6), false, false, 0, 0, List.of(h1, handover(2, alice.id(), bob.id(), 11, 3))),
                save(played(carol, 8), false, true), save(played(alice, 9), false, true));
        saveAll(save(played(alice, 10), false, true), save(played(alice, 11), false, true), save(played(bob, 12), false, true));
        saveAll(new Save(played(alice, 31), false, false, 0, 0, List.of(handover(3, bob.id(), alice.id(), 20, 1),
                handover(3, bob.id(), alice.id(), 21, 2), handover(3, carol.id(), alice.id(), 22, 3))));
        beat();
        saveAll(save(played(carol, 13), false, false));
        durables();

        // A save sequence moved behind the store's back: the character is read again and written against what is stored.
        sql("UPDATE characters SET save_seq = save_seq + 3, fatigue = 1 WHERE id = " + bob.id());
        saveAll(save(played(bob, 14), false, false));
        // A holder moved: the session is lost, nothing written, and the character no longer held here.
        sql("UPDATE characters SET holder = holder + 5 WHERE id = " + carol.id());
        saveAll(save(played(carol, 15), false, false), save(played(alice, 16), false, false));
        saveAll(save(played(carol, 17), false, false));
        answered("stamp carol 1 x", store.stampLogin(carol.id(), 1, "x"));
        op("epoch carol", String.valueOf(store.epochOf(Logins.usernameToHash("carol"))));

        // A logout: the final save, the session released; then the name logs in again, its read still current.
        saveAll(save(played(alice, 18), true, false));
        op("epoch alice", String.valueOf(store.epochOf(Logins.usernameToHash("alice"))));
        saveAll(save(played(alice, 19), false, false));
        alice = login("alice", false, null);
        saveAll(save(played(alice, 20), false, true), save(played(alice, 21), true, false));

        // A claim let go without a save; a claim whose store forgot it, taken back.
        CharacterRow dave = login("dave", false, null);
        answered("release dave", store.release(dave.id()));
        answered("release dave", store.release(dave.id()));
        dave = login("dave", false, null);
        saveAll(save(played(dave, 22), false, false));
        reopen();
        saveAll(save(played(dave, 23), false, false));
        dave = login("dave", false, null);
        bob = login("Bob 2", false, null);
        saveAll(save(played(dave, 24), true, false), save(played(bob, 25), true, false));
        // The session a moved holder left behind names this instance with nothing held: taken back too.
        carol = login("carol", false, null);
        saveAll(save(played(carol, 26), false, true));
        saveAll(save(played(carol, 27), true, true));
        // A login a session token opened: the claim names it the session's opener, the logout keeps it open.
        byte[] token = new byte[32];
        java.util.Arrays.fill(token, (byte) 0xAB);
        sql("INSERT INTO session_tokens (token_hash, kind, account_id, user_id, created_ms, expires_ms, idle_ms)"
                + " SELECT '\\x" + java.util.HexFormat.of().formatHex(token) + "'::bytea, 'launcher', NULL, user_id, 1, 99999999999999, 60000"
                + " FROM accounts WHERE username = 'dave'");
        dave = login("dave", false, token);
        saveAll(save(played(dave, 28), false, true));
        saveAll(save(played(dave, 29), true, false));
        // A token that is another user's opens nothing: the login goes on as a password's.
        login("erin", false, token);
        sanctions(alice.id(), bob.id(), carol.id());
        history(alice.id(), bob.id());
        auctions();
        hosted();
        clans();
        security();
        accountCommands();
        beat();
        store.close();
        op("close", "ok");

        CacheKeys keys = new CacheKeys(db);
        for (String name : names) {
            CharacterRow row = db.tx(c -> PgCharacterStore.readCharacter(c, "world", name, keys));
            ops.add("final " + escape(name) + " " + file(row));
        }
        node.close();
        db.close();
        Files.write(out.resolve("ops.txt"), ops);
        new PrintStream(System.out, true, StandardCharsets.UTF_8).println("database " + database);
    }

    // ---- the saved digests ----

    static final String[] DIGEST_NAMES = {"alice", "Bob 2", "carol", "dave", "erin", "Frank", "gus 7", "hal", "ivy", "jo"};

    static GameWorld world(Path dataRoot, String conf) throws IOException {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        return new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(20260112L), 1_750_000_000_000L,
                config.game().gameTick());
    }

    /** The first {@code count} item ids from {@code from} on that {@code wanted} takes. */
    static List<Integer> items(Definitions defs, int from, int count, java.util.function.Predicate<ItemDef> wanted) {
        List<Integer> out = new ArrayList<>();
        for (int id = from; id < defs.items().size() && out.size() < count; id++) {
            if (wanted.test(defs.item(id))) {
                out.add(id);
            }
        }
        if (out.size() < count) {
            throw new IllegalStateException("the world has " + out.size() + " of the " + count + " items asked for");
        }
        return out;
    }

    /**
     * {@link #played} with experience on both sides of what an int and an unsigned int hold, and containers of the
     * world's own items: worn pieces, stacks, notes, a wielded flag on what cannot be worn, two pieces of one slot, a
     * preset's item the world does not define.
     */
    static CharacterRow digestRow(CharacterRow row, int seed, Definitions defs) {
        CharacterRow r = played(row, seed);
        int skills = row.level().length;
        int[] level = new int[skills];
        int[] max = new int[skills];
        long[] xp = new long[skills];
        for (int i = 0; i < skills; i++) {
            max[i] = 1 + (i * 7 + seed * 13) % 99;
            level[i] = Math.max(0, max[i] - (i + seed) % 4 + (i == 2 ? 5 : 0));
            xp[i] = (i + 1) * seed * 100_003L;
        }
        xp[1] = 0x7FFF_FFFFL + seed % 2;
        xp[2] = 0xFFFF_FFFFL - seed % 2;
        xp[4] = 0x1_0000_0000L * seed + 5;
        xp[6] = 0x8000_0000L + seed * 1_000L;
        if (seed % 3 == 0) {
            xp[5] = Long.MAX_VALUE - seed;
        }
        // One piece per equipment slot, in id order; the stacks that are worn (arrows, bolts) apart.
        List<Integer> worn = new ArrayList<>();
        java.util.Set<Integer> slots = new java.util.HashSet<>();
        for (int id : items(defs, 0, 400, d -> d.isWearable() && !d.isStackable())) {
            if (slots.add(defs.item(id).wornItemIndex())) {
                worn.add(id);
            }
        }
        List<Integer> wornStacks = items(defs, 0, 2, d -> d.isWearable() && d.isStackable());
        List<Integer> stacks = items(defs, 0, 6, d -> d.isStackable() && !d.isWearable());
        List<Integer> plain = items(defs, 0, 12, d -> !d.isStackable() && !d.isWearable());
        int sameSlot = items(defs, worn.get(0) + 1, 1,
                d -> d.isWearable() && !d.isStackable() && d.wornItemIndex() == defs.item(worn.get(0)).wornItemIndex()).get(0);

        List<CharacterRow.Slot> inv = new ArrayList<>();
        int held = seed % 5 == 0 ? 0 : seed % 5 == 1 ? Player.INVENTORY_SIZE : 4 + 3 * seed;
        for (int i = 0; i < Math.min(held, Player.INVENTORY_SIZE); i++) {
            switch (i % 6) {
                case 0 -> inv.add(new CharacterRow.Slot(i, worn.get((i / 6 + seed) % worn.size()), 1, false, seed % 2 == 0));
                case 1 -> inv.add(new CharacterRow.Slot(i, stacks.get((i + seed) % stacks.size()), 1_000_000 * seed + i, false, false));
                case 2 -> inv.add(new CharacterRow.Slot(i, plain.get((i + seed) % plain.size()), 1 + i * seed, true, false));
                case 3 -> inv.add(new CharacterRow.Slot(i, plain.get((i * seed) % plain.size()), 1, false, seed % 3 == 0));
                case 4 -> inv.add(new CharacterRow.Slot(i, i == 4 ? sameSlot : worn.get(i % worn.size()), 1, false, true));
                default -> inv.add(new CharacterRow.Slot(i, wornStacks.get(seed % 2), 250 + seed, false, seed % 3 != 1));
            }
        }
        List<CharacterRow.Slot> eq = new ArrayList<>();
        if (seed % 4 != 0) {
            for (int i = 0; i < Math.min(worn.size(), 2 + seed); i++) {
                int id = worn.get((i + seed) % worn.size());
                eq.add(new CharacterRow.Slot(defs.item(id).wornItemIndex(), id, 1, false, true));
            }
            int arrows = wornStacks.get(seed % 2);
            eq.add(new CharacterRow.Slot(defs.item(arrows).wornItemIndex(), arrows, 5_000 + seed, false, true));
            if (seed % 4 == 2) {
                eq.add(new CharacterRow.Slot(defs.item(worn.get(0)).wornItemIndex(), sameSlot, 1, false, true));
                eq.add(new CharacterRow.Slot(3, plain.get(0), 1, false, true));
            }
        }
        List<CharacterRow.Slot> bank = new ArrayList<>();
        for (int i = 0; i < (seed % 4 == 3 ? 0 : 11 * seed); i++) {
            int id = i % 3 == 0 ? stacks.get(i % stacks.size()) : i % 3 == 1 ? plain.get(i % plain.size()) : worn.get(i % worn.size());
            bank.add(new CharacterRow.Slot(i, id, i % 3 == 0 ? Integer.MAX_VALUE - i * seed : 1 + i, i % 7 == 3, false));
        }
        List<CharacterRow.Preset> presets = seed % 5 == 4 ? null
                : seed % 2 == 0 ? List.of(CharacterRow.Preset.EMPTY, new CharacterRow.Preset(
                        List.of(new CharacterRow.Slot(0, stacks.get(0), 500 + seed, false, false),
                                new CharacterRow.Slot(3, plain.get(1), 2, true, false), new CharacterRow.Slot(7, plain.get(2), 9, false, false),
                                new CharacterRow.Slot(9, defs.items().size() + 50, 1, false, false)),
                        List.of(new CharacterRow.Slot(defs.item(worn.get(1)).wornItemIndex(), worn.get(1), 1, false, false))))
                : List.of(new CharacterRow.Preset(List.of(new CharacterRow.Slot(1, stacks.get(1), seed, false, false)),
                        List.of(new CharacterRow.Slot(defs.item(wornStacks.get(0)).wornItemIndex(), wornStacks.get(0), 77, false, false))),
                        CharacterRow.Preset.EMPTY);
        Map<Integer, Integer> quests = new LinkedHashMap<>(r.quests());
        quests.put(30 + seed, 0);
        quests.put(1, -2);
        quests.put(11, seed % 2 == 0 ? -1 : 100 + seed);
        Map<Integer, Integer> kills = new LinkedHashMap<>(r.kills());
        kills.put(200 + seed, Integer.MAX_VALUE - seed);
        kills.put(0, 0);
        Map<String, Object> cache = new TreeMap<>(r.cache());
        if (seed % 2 == 0) {
            cache.remove("last_spell_cast");
        }
        if (seed % 4 == 1) {
            cache.put("preferredLanguage", seed == 1 ? "es" : "tlh");
        }
        cache.put("negative", -seed);
        cache.put("bank_pin", "$2a$10$" + "x".repeat(seed));
        return with(r, r.x(), r.y(), r.lastLogin(), r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), level, max, xp, inv, eq, bank,
                cache, quests, kills, r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), presets, r.expCaps());
    }

    /**
     * Each stored character's digest as {@code GameServer.saved} computes it, in the order it reads them, and the
     * text it answers.
     */
    static List<String> digests(GameWorld world, CharacterStore store) {
        Logins logins = new Logins(world, store, Handoff.waiting(world.notBuilt), SkillTable.of(world.config), false, 0, 0, 0,
                new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return false;
                    }

                    @Override
                    public int count() {
                        return 0;
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return false;
                    }
                });
        Digest digest = new Digest();
        List<String> lines = new ArrayList<>();
        StringBuilder out = new StringBuilder("{");
        for (Player p : logins.offlinePlayers()) {
            for (int k = 0; k < Player.BANK_PRESETS; k++) {
                java.util.Arrays.fill(p.presetInventory[k], null);
                java.util.Arrays.fill(p.presetEquipment[k], null);
            }
            long[] h = digest.saved(world, p);
            int mask = 0;
            StringBuilder hashes = new StringBuilder();
            StringBuilder line = new StringBuilder(escape(p.username));
            for (int c = 0; c < h.length; c++) {
                line.append(' ').append(String.format("%016x", h[c]));
                if (h[c] != 0) {
                    mask |= 1 << c;
                    hashes.append(hashes.length() == 0 ? "" : ",").append('"').append(String.format("%016x", h[c])).append('"');
                }
            }
            lines.add(line.toString());
            out.append(out.length() == 1 ? "" : ",").append('"').append(p.username).append("\":{\"mask\":").append(mask)
                    .append(",\"hashes\":[").append(hashes).append("]}");
        }
        lines.add("json " + out.append('}'));
        return lines;
    }

    void world(Database.Config config) {
        db = Database.open(config);
        Deployment deployment = new Deployment(db, new NoBus(Endpoint.Mode.STEPPED), Duration.ofDays(1), Duration.ofDays(1));
        deployment.defineRealm("world");
        node = deployment.register(1, "parity", "world", true);
        store = open();
    }

    void digestsSeed(Path dataRoot, String conf) throws Exception {
        Files.createDirectories(out);
        GameWorld world = world(dataRoot, conf);
        SkillTable skills = SkillTable.of(world.config);
        levels = skills.minLevels();
        xp = skills.newXp();
        Database.Config scratch = Database.scratch(config(host, "postgres", user, "fastrsc parity"), "jdigest");
        world(scratch);
        for (int i = 0; i < DIGEST_NAMES.length; i++) {
            create(DIGEST_NAMES[i], "pw" + i, "10.0.0." + i, 1_700_000_000L + i);
        }
        // Saved while they play, then as they log out, two of them in one pass; the last never logs in.
        List<Save> last = new ArrayList<>();
        for (int i = 0; i < DIGEST_NAMES.length - 1; i++) {
            CharacterRow claimed = login(DIGEST_NAMES[i], false, null);
            saveAll(save(digestRow(claimed, 20 + i, world.image.definitions()), false, true));
            Save logout = save(digestRow(claimed, 1 + i, world.image.definitions()), true, false);
            if (i < 2) {
                last.add(logout);
            } else {
                saveAll(logout);
            }
        }
        saveAll(last.toArray(Save[]::new));
        for (String line : ops) {
            if (line.startsWith("=> ") && (line.contains("error") || line.contains("refused") || line.equals("=> none"))) {
                throw new IllegalStateException("the store refused a call of the seed: " + ops);
            }
        }
        Files.write(out.resolve("java.digests"), digests(world, store));
        store.close();
        node.close();
        db.close();
        new PrintStream(System.out, true, StandardCharsets.UTF_8)
                .println("database " + scratch.url().substring(scratch.url().lastIndexOf('/') + 1));
    }

    void digestsOf(String database, Path dataRoot, String conf, Path file) throws Exception {
        GameWorld world = world(dataRoot, conf);
        SkillTable skills = SkillTable.of(world.config);
        levels = skills.minLevels();
        xp = skills.newXp();
        world(config(host, database, user, "fastrsc verify"));
        Files.write(file, digests(world, store));
        store.close();
        node.close();
        db.close();
    }

    static void verify(String host, String user, String database, Path out) throws IOException {
        Database db = Database.reader(config(host, database, user, "fastrsc verify"));
        CacheKeys keys = new CacheKeys(db);
        int rows = 0;
        int differing = 0;
        for (String line : Files.readAllLines(out.resolve("ops.txt"))) {
            if (!line.startsWith("final ")) {
                continue;
            }
            String[] p = line.split(" ");
            String expected = Files.readString(out.resolve(p[2]));
            String name = p[1].replace("\\s", " ");
            CharacterRow row = db.tx(c -> PgCharacterStore.readCharacter(c, "world", name, keys));
            String got = row == null ? "none\n" : dump(row);
            rows++;
            if (!got.equals(expected)) {
                differing++;
                String[] a = expected.split("\n");
                String[] b = got.split("\n");
                for (int i = 0; i < Math.max(a.length, b.length); i++) {
                    String x = i < a.length ? a[i] : "<end>";
                    String y = i < b.length ? b[i] : "<end>";
                    if (!x.equals(y)) {
                        System.out.println("differs " + p[1] + " line " + (i + 1) + ": java's save [" + x + "] the other's [" + y + "]");
                        break;
                    }
                }
            }
        }
        db.close();
        System.out.println("verified " + rows + " rows, " + differing + " differing");
        if (differing != 0) {
            System.exit(1);
        }
    }
}
