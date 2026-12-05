package fastrsc.backbone.importer;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.bus.Message;
import fastrsc.server.market.AuctionStore;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;

/**
 * Upstream accounts into fastrsc's schema (design §9), one transaction each: a new account under the name the importer
 * was handed, its rank the {@code group} hook's answer, its character in the realm the policy names, the socials, the
 * former names, what the policy carries over, and the provenance row. Every account handed over leaves an
 * {@code imports} row, imported or refused, with the source server, the upstream account and the export's timestamp.
 *
 * <p>The design's rules (§9), fixed here rather than asked:
 * <ul>
 *   <li><b>Once per source character, ever.</b> A second import of the same (source server, upstream account) is
 *       refused at "repeat"; {@code imports_once} holds it against two imports at once.
 *   <li><b>The source's bans, mutes and offences are ignored.</b> They are recorded as provenance and nothing more: the
 *       account has no ban ({@code banned_until_ms} 0) and no mute, as the cache's mutes ({@code mute_expires},
 *       {@code global_mute}, {@code shadow_mute}, Player.java:1351-1374), the user's flags, are not carried.
 *   <li><b>The name is the importer's choice,</b> by default the old one. It must pass registration's rules for the
 *       realm's conf, upstream's reserved names among them, and be free across the deployment; a taken or refused name
 *       is answered at "name" and the chooser is asked again ({@link NameChooser}), so a reserved old name ("Mod Bob")
 *       forces a new one.
 *   <li><b>Clans start empty.</b> The account's {@code clan_players} row is kept aside and named in the report; the
 *       character is in no clan.
 * </ul>
 */
public final class Importer {

    /** Where an account comes from. */
    public record Source(String kind, String server, long exportedAt, boolean signed, ImportPolicy.Sanctions sanctions) {

        /** An upstream database read at {@code readAt}: its players rows hold the bans and mutes. */
        public static Source database(String server, long readAt) {
            return new Source("database", server, readAt, false, null);
        }

        /**
         * The website's export: its players row has the bans, mutes and offences reset to 0
         * (PlayerExportService.php:188), so they come from metadata.txt.
         */
        public static Source websiteExport(String server, long timestamp, ImportPolicy.Sanctions metadata) {
            return new Source("website-export", server, timestamp, true, metadata);
        }
    }

    /**
     * A realm as the importer writes into it: its skills' short names, lower-cased, in id order (the columns of
     * upstream's skills tables, MySqlQueries.java:54-63), each one's starting level and experience, where an equipped
     * item sits ({@code -1} for an item that cannot be worn), which upstream's {@code equipped} table does not keep,
     * the realm conf's name rules ({@code char_name_can_contain_mod}, {@code char_name_can_equal_global}), how many
     * stacks a bank holds ({@code World.maxBankSize}, World.java:147), whether it keeps bank presets
     * ({@code want_bank_presets}), which items it defines and which of them stack, which a preset's bytes are read by, and
     * whether it has an auction house ({@code spawn_auction_npcs}), and whether its worlds keep recovery questions and
     * contact details ({@code account_recovery}).
     */
    public record Realm(List<String> skills, int[] startLevel, int[] startXp, IntUnaryOperator wieldPosition, boolean nameCanContainMod,
            boolean nameCanEqualGlobal, int maxBankSize, boolean bankPresets, IntPredicate itemDefined, IntPredicate stackable,
            boolean auctionHouse, boolean accountRecovery) {}

    private final Deployment deployment;
    private final Database db;
    private final fastrsc.backbone.store.CacheKeys keys;
    private final ImportPolicy policy;
    private final Map<String, Realm> realms;

    /** @param deployment the database the import writes, and the bus that tells its running worlds */
    public Importer(Deployment deployment, ImportPolicy policy, Map<String, Realm> realms) {
        this.deployment = deployment;
        this.db = deployment.db();
        this.keys = new fastrsc.backbone.store.CacheKeys(this.db);
        this.policy = policy;
        this.realms = Map.copyOf(realms);
    }

    /**
     * Every account of {@code src}, in id order, each under the name {@code names} chooses: asked first with no refusal,
     * then again with each refusal of its name, until a name is taken up or it gives up.
     */
    public ImportReport importAll(UpstreamSchema src, Source source, NameChooser names) throws SQLException {
        List<ImportReport.Entry> out = new ArrayList<>();
        for (long id : src.accounts()) {
            out.add(importNamed(src, id, source, names));
        }
        return ImportReport.of(out);
    }

    /**
     * One account under the name {@code names} chooses. A name that breaks the rules or is held is answered before any
     * row is written; only one taken in between (by a registration, or another import) is refused inside the import,
     * leaving a refused row, and asked again too.
     */
    public ImportReport.Entry importNamed(UpstreamSchema src, long id, Source source, NameChooser names) throws SQLException {
        UpstreamAccount a;
        try {
            a = src.account(id);
        } catch (UpstreamSchema.Unreadable e) {
            return importOne(src, id, source, "");
        }
        ImportPolicy.Candidate c = new ImportPolicy.Candidate(source.server(), a.id(), a.username(), source.exportedAt());
        Optional<String> realm = policy.realmFor(c);
        // What refuses whatever the name, refused before anyone is asked for one.
        boolean refusedAnyway = realm.isEmpty() || !realms.containsKey(realm.get())
                || a.groupId() != 10 && policy.group(c, a.groupId()) instanceof ImportPolicy.GroupDecision.Refuse
                || (!a.auctions().isEmpty() || !a.expiredAuctions().isEmpty())
                        && policy.market(c, a.auctions().size(), a.expiredAuctions().size()) instanceof ImportPolicy.MarketDecision.Refuse
                || priorImport(c).isPresent();
        if (refusedAnyway) {
            return importOne(src, id, source, a.username());
        }
        String refused = null;
        while (true) {
            String name = names.choose(c, refused);
            if (name == null) {
                return importChecked(src, id, source, null, refused);
            }
            refused = nameRefusal(name, realm.get());
            if (refused != null) {
                continue;
            }
            ImportReport.Entry e = importOne(src, id, source, name);
            if (e.outcome() == ImportReport.Outcome.IMPORTED || !"name".equals(e.hook())) {
                return e;
            }
            refused = e.why();
        }
    }

    /**
     * Why {@code name} cannot be taken in {@code realm}, or null when it can: registration's tests for a custom client
     * (CharacterCreateRequest.java:50-60, :133-160: the name set, two to twelve characters, the disallowed words under the
     * realm conf's flags), then the deployment's names and their hashes.
     */
    public String nameRefusal(String name, String realm) {
        Realm r = realms.get(realm);
        if (r == null) {
            throw new IllegalArgumentException("the importer has no shape for realm " + realm);
        }
        String rule = nameRule(name, r.nameCanContainMod(), r.nameCanEqualGlobal());
        if (rule != null) {
            return rule;
        }
        return db.tx(c -> holder(c, name, Logins.usernameToHash(name)) == null ? null : name + " is taken");
    }

    /**
     * Registration's tests of a name (CharacterCreateRequest.java:50-60, :153-164), under a realm conf's two flags:
     * the client's name set, two to twelve characters, and upstream's disallowed and reserved names
     * ({@code isDisallowedUsername}, :317-394: a staff word such as "mod" alone or set apart, "global", the friends
     * list's own names), and the names only an Admin gives ({@link fastrsc.server.login.AdminOnlyNames}); null when it
     * passes.
     */
    public static String nameRule(String name, boolean canContainMod, boolean canEqualGlobal) {
        return nameRule(name, canContainMod, canEqualGlobal, false);
    }

    /**
     * {@link #nameRule(String, boolean, boolean)}, a name only an Admin gives passing when {@code adminOnly} says the
     * operator or an Admin gives it.
     */
    public static String nameRule(String name, boolean canContainMod, boolean canEqualGlobal, boolean adminOnly) {
        String code = nameRuleCode(name, canContainMod, canEqualGlobal, adminOnly);
        if (code == null) {
            return null;
        }
        return switch (code) {
            case CHARACTERS -> "a name holds letters, digits and single spaces, with none at either end";
            case LENGTH -> "a name is two to twelve characters";
            default -> name + " is not allowed";
        };
    }

    /** {@link #nameRule(String, boolean, boolean, boolean)}'s refusal as a code: its letters, its length, or not allowed. */
    public static final String CHARACTERS = "characters";
    public static final String LENGTH = "length";
    public static final String NOT_ALLOWED = "not_allowed";

    /** Which of registration's tests {@code name} fails, as {@link #CHARACTERS}, {@link #LENGTH} or {@link #NOT_ALLOWED}; null for none. */
    public static String nameRuleCode(String name, boolean canContainMod, boolean canEqualGlobal, boolean adminOnly) {
        if (name.isEmpty() || !sanitized(name).equals(name)) {
            return CHARACTERS;
        }
        if (name.length() < 2 || name.length() > 12) {
            return LENGTH;
        }
        if (fastrsc.server.login.RegisterRequest.disallowed(name, canContainMod, canEqualGlobal)) {
            return NOT_ALLOWED;
        }
        // A name only an Admin gives is refused as a reserved one, a deliberate deviation (design §2, D-admin-only-names).
        if (!adminOnly && fastrsc.server.login.AdminOnlyNames.holds(name)) {
            return NOT_ALLOWED;
        }
        return null;
    }

    /**
     * {@code DataConversions.sanitizeUsername} (DataConversions.java:470-474) after the client's name set
     * (LoginPacketHandler.java:735): what a registration of this name would be made under.
     */
    private static String sanitized(String name) {
        return name.replaceAll("[^=,\\da-zA-Z\\s]|(?<!,)\\s", " ").trim();
    }

    /** A refusal, with the hook that made it. */
    private static final class Refused extends Exception {
        final String hook;

        Refused(String hook, String why) {
            super(why, null, false, false);
            this.hook = hook;
        }
    }

    /**
     * One account under {@code name}, null for none chosen (refused at "name"). A source row that does not read
     * ({@link UpstreamSchema.Unreadable}), or a write the database refuses, refuses this account alone, at the hook
     * "read" or "error", and is recorded like any refusal. A failure of the source database itself is thrown.
     */
    public ImportReport.Entry importOne(UpstreamSchema src, long id, Source source, String name) throws SQLException {
        return importChecked(src, id, source, name, null);
    }

    /** @param gaveUp with no name chosen, why the last one chosen was refused; null when none was */
    private ImportReport.Entry importChecked(UpstreamSchema src, long id, Source source, String name, String gaveUp) throws SQLException {
        UpstreamAccount a;
        try {
            a = src.account(id);
        } catch (UpstreamSchema.Unreadable e) {
            UpstreamAccount stub = new UpstreamAccount(id, "", "", "", "", 10, 0, 0, 0, 0, 0, 0, 0, 0, true, false, false, 0, 0, 0, 0, 0,
                    0, true, 0, "", 0, "", "0", "0", 0, 0, 0, 0, 0, Map.of(), List.of(), List.of(), List.of(), List.of(), List.of(),
                    Map.of(), List.of(), List.of(), null, List.of(), List.of(), List.of(), List.of(), Map.of(), UpstreamAccount.Security.NONE);
            ImportPolicy.Candidate c = new ImportPolicy.Candidate(source.server(), id, "", source.exportedAt());
            return refuse(c, stub, source, new ImportPolicy.Sanctions("0", "0", 0), null, "read", e.getMessage());
        }
        try {
            return importAccount(a, source, name, gaveUp);
        } catch (Database.DatabaseException e) {
            ImportPolicy.Candidate c = new ImportPolicy.Candidate(source.server(), a.id(), a.username(), source.exportedAt());
            if (onceOnly(e)) {
                return refuse(c, a, source, sanctions(a, source), null, "repeat", "imported at the same time by another import");
            }
            return refuse(c, a, source, sanctions(a, source), null, "error", e.getMessage());
        }
    }

    private static ImportPolicy.Sanctions sanctions(UpstreamAccount a, Source source) {
        return source.sanctions() != null ? source.sanctions() : new ImportPolicy.Sanctions(a.banned(), a.muted(), a.offences());
    }

    /** Whether the database refused the write on {@code imports_once}: another import of the account committed first. */
    private static boolean onceOnly(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof org.postgresql.util.PSQLException p && "23505".equals(p.getSQLState())
                    && p.getServerErrorMessage() != null && "imports_once".equals(p.getServerErrorMessage().getConstraint())) {
                return true;
            }
        }
        return false;
    }

    private ImportReport.Entry importAccount(UpstreamAccount a, Source source, String name, String gaveUp) {
        ImportPolicy.Candidate c = new ImportPolicy.Candidate(source.server(), a.id(), a.username(), source.exportedAt());
        ImportPolicy.Sanctions s = sanctions(a, source);
        List<String> warnings = new ArrayList<>();
        String realmName = null;
        try {
            realmName = policy.realmFor(c).orElseThrow(() -> new Refused("realm", "no realm for source server " + source.server()
                    + ": the deployment config maps none (import." + source.server().toLowerCase(java.util.Locale.ROOT) + ")"));
            Realm realm = realms.get(realmName);
            if (realm == null) {
                throw new Refused("realm", "the importer has no shape for realm " + realmName);
            }
            // Any group but 10 is staff on its server (Group.java:8-16); it comes over as the policy maps it, a player
            // by default, a deliberate deviation (design §2, D-import-staff).
            int group = a.groupId();
            if (group != 10) {
                int from = group;
                switch (policy.group(c, group)) {
                    case ImportPolicy.GroupDecision.Refuse r -> throw new Refused("group", r.why());
                    case ImportPolicy.GroupDecision.Demote d -> group = 10;
                    case ImportPolicy.GroupDecision.Assign as -> group = as.group();
                    case ImportPolicy.GroupDecision.Keep k -> {}
                }
                warnings.add("source group " + from + " (" + ImportPolicy.GROUPS.getOrDefault(from, "unknown") + ") imported as "
                        + group);
            }
            // A source ban refuses a login upstream (LoginRequest.java:254-263); here it is reported and ignored, a
            // deliberate deviation (design §2, D-import-sanctions).
            if (active(s.banned(), source.exportedAt()) || active(s.muted(), source.exportedAt()) || s.offences() != 0) {
                warnings.add("ignored: banned " + s.banned() + ", muted " + s.muted() + ", offences " + s.offences());
            }
            // A cancel and a collection put a listing's items and a claim in the bank (CancelMarketItemTask.java:52-56,
            // PlayerCollectItemsTask.java:40-48); by default they carry into the realm's house, a
            // deliberate deviation (design §2, D-import-auctions).
            ImportPolicy.MarketDecision market = null;
            if (!a.auctions().isEmpty() || !a.expiredAuctions().isEmpty()) {
                market = policy.market(c, a.auctions().size(), a.expiredAuctions().size());
                if (market instanceof ImportPolicy.MarketDecision.Refuse r) {
                    throw new Refused("market", r.why());
                }
                if (market instanceof ImportPolicy.MarketDecision.Carry && !realm.auctionHouse()) {
                    warnings.add("auction house: realm " + realmName + " has none (spawn_auction_npcs off), so returned to the bank");
                    market = new ImportPolicy.MarketDecision.Bank();
                }
            }
            // A repeat refuses whatever the name, so before the name's rules: the write tests it again under its lock.
            Optional<PriorImport> prior = priorImport(c);
            if (prior.isPresent()) {
                throw repeat(prior.get());
            }
            if (name == null) {
                throw new Refused("name", gaveUp == null ? "no name was chosen" : gaveUp + ", and no other name was chosen");
            }
            // Registration's rules (CharacterCreateRequest.java:317-394), which upstream applies to no import, a
            // deliberate deviation (design §2, D-reserved-names).
            String rule = nameRule(name, realm.nameCanContainMod(), realm.nameCanEqualGlobal());
            if (rule != null) {
                throw new Refused("name", rule);
            }
            Translated t = translate(a, name, realm, group, market, warnings);
            boolean recovery = policy.accountRecovery().orElse(realm.accountRecovery());
            if (!recovery && !a.security().isEmpty()) {
                // The account keeps none of them, a deliberate deviation (design §2, D-security-details-unkept).
                warnings.add("not carried, " + (policy.accountRecovery().isPresent() ? "import_account_recovery false"
                        : "account_recovery off") + ": " + securityRows(a.security()));
            }
            String r = realmName;
            ImportPolicy.MarketDecision md = market;
            List<Message> after = new ArrayList<>();
            List<String> reported = new ArrayList<>();
            long[] written = db.tx(conn -> {
                try {
                    // The transaction may run again after a deadlock: each attempt reports from the translation's warnings.
                    reported.clear();
                    reported.addAll(warnings);
                    after.clear();
                    List<Message> news = new ArrayList<>();
                    long[] w = write(conn, c, a, name, source, s, r, t, md, recovery, reported, news);
                    // The account goes on the bus with its rows, so every running world's account index takes it at a tick
                    // boundary, as a registration's does (PgCharacterStore's account message); the auction house's rows
                    // carried with it, so every world of the realm holds them.
                    news.addFirst(announcement(conn, w[0]));
                    for (Message m : news) {
                        if (!deployment.bus().announceWithin(conn, m)) {
                            after.add(m);
                        }
                    }
                    return w;
                } catch (Refused e) {
                    throw new RefusedInTransaction(e);
                }
            });
            after.forEach(deployment.bus()::announce);
            return new ImportReport.Entry(c, ImportReport.Outcome.IMPORTED, null, null, realmName, written[0], written[1], written[2],
                    List.copyOf(reported));
        } catch (Refused e) {
            return refuse(c, a, source, s, realmName, e.hook, e.getMessage());
        } catch (RefusedInTransaction e) {
            return refuse(c, a, source, s, realmName, e.refused.hook, e.refused.getMessage());
        }
    }

    /**
     * The account message of {@code account}, as its row now stands and as a world's boot reads it
     * ({@code PgCharacterStore.accounts}): the name, the former name and the rank, the same in every realm.
     */
    private static Message announcement(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT a.username, a.former_name, u.rank FROM accounts a JOIN users u ON u.id = a.user_id"
                + " WHERE a.id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return Message.of(Message.EVERY_WORLD, Wire.ACCOUNT, Wire.account(new Wire.Account("", rs.getString(1),
                        rs.getString(2), rs.getInt(3))));
            }
        }
    }

    private static final class RefusedInTransaction extends RuntimeException {
        final Refused refused;

        RefusedInTransaction(Refused r) {
            super(r.getMessage(), null, false, false);
            this.refused = r;
        }
    }

    /**
     * A ban or mute that had not run out at the export: "-1" for good, "0" none, else epoch milliseconds until
     * (LoginRequest.java:254-262, Player.java:2120-2127).
     */
    static boolean active(String value, long at) {
        if (value == null || value.isBlank() || value.equals("0")) {
            return false;
        }
        try {
            long until = Long.parseLong(value.trim());
            return until == -1 || until > at;
        } catch (NumberFormatException e) {
            return true;
        }
    }

    /** A skill table's column as upstream's int, kept aside as it stood; a table with no row as the int's least value. */
    private static int column(long v) {
        return v == UpstreamSchema.NO_SKILL_ROW ? Integer.MIN_VALUE : (int) v;
    }

    /** The upstream account as one of the realm's characters, before anything is written: its group the rank the account takes. */
    private record Translated(CharacterRow row, Map<String, List<Map<String, Object>>> leftovers) {}

    private Translated translate(UpstreamAccount a, String name, Realm realm, int group, ImportPolicy.MarketDecision market,
            List<String> warnings) throws Refused {
        int n = realm.skills().size();
        int[] level = new int[n];
        int[] max = new int[n];
        long[] xp = new long[n];
        for (int i = 0; i < n; i++) {
            long[] v = a.skills().get(realm.skills().get(i));
            level[i] = v != null && v[0] != UpstreamSchema.NO_SKILL_ROW ? (int) v[0] : realm.startLevel()[i];
            max[i] = v != null && v[1] != UpstreamSchema.NO_SKILL_ROW ? (int) v[1] : realm.startLevel()[i];
            // Upstream's int read unsigned, as it compares it with the limit (Skills.java:214).
            xp[i] = Integer.toUnsignedLong(v != null && v[2] != UpstreamSchema.NO_SKILL_ROW ? (int) v[2] : realm.startXp()[i]);
        }
        Map<String, List<Map<String, Object>>> leftovers = new LinkedHashMap<>(a.leftovers());
        List<Map<String, Object>> unknownSkills = new ArrayList<>();
        // A skill the realm lacks is kept aside once trained: one never trained holds only its starting level.
        for (Map.Entry<String, long[]> e : a.skills().entrySet()) {
            if (!realm.skills().contains(e.getKey()) && e.getValue()[2] != 0 && e.getValue()[2] != UpstreamSchema.NO_SKILL_ROW) {
                Map<String, Object> row = new LinkedHashMap<>();
                row.put("skill", e.getKey());
                row.put("current", column(e.getValue()[0]));
                row.put("max", column(e.getValue()[1]));
                row.put("xp", column(e.getValue()[2]));
                unknownSkills.add(row);
            }
        }
        if (!unknownSkills.isEmpty()) {
            leftovers.put("skills", unknownSkills);
            warnings.add("skills the realm lacks kept aside: " + unknownSkills.stream().map(r -> (String) r.get("skill")).toList());
        }
        List<CharacterRow.Slot> inventory = new ArrayList<>();
        for (int i = 0; i < a.inventory().size(); i++) {
            UpstreamAccount.Item it = a.inventory().get(i);
            inventory.add(new CharacterRow.Slot(i, it.catalogId(), it.amount(), it.noted(), it.wielded()));
        }
        // Each equipped item at its definition's wield position (PlayerService.java:267).
        Map<Integer, CharacterRow.Slot> worn = new TreeMap<>();
        for (UpstreamAccount.Item it : a.equipped()) {
            int pos = realm.wieldPosition().applyAsInt(it.catalogId());
            if (pos < 0) {
                throw new Refused("translate", "equipped item " + it.catalogId() + " has no wield position in the realm");
            }
            if (worn.put(pos, new CharacterRow.Slot(pos, it.catalogId(), it.amount(), it.noted(), true)) != null) {
                throw new Refused("translate", "two equipped items for wield position " + pos);
            }
        }
        List<CharacterRow.Slot> bank = new ArrayList<>();
        for (int i = 0; i < a.bank().size(); i++) {
            UpstreamAccount.Item it = a.bank().get(i);
            bank.add(new CharacterRow.Slot(i, it.catalogId(), it.amount(), it.noted(), false));
        }
        if (market instanceof ImportPolicy.MarketDecision.Bank) {
            bankTheMarket(a, realm, bank, leftovers, warnings);
        }
        // The source's membership is kept aside, not carried, a deliberate deviation (design §2, D-import-clans).
        List<Map<String, Object>> clans = leftovers.get("clan_players");
        if (clans != null) {
            warnings.add("clans start empty: the source's clan membership " + clans.stream().map(r -> "clan " + r.get("clan_id") + " rank "
                    + r.get("rank")).toList() + " kept aside, not carried");
        }
        Map<String, Object> cache = new TreeMap<>();
        List<Map<String, Object>> badCache = new ArrayList<>();
        List<String> mutes = new ArrayList<>();
        for (UpstreamAccount.Cache k : a.cache()) {
            // The user's flags' keys are the source's mutes (Player.java:1351-1374), which are ignored.
            if (CharacterStore.Flag.NAMES.contains(k.key())) {
                mutes.add(k.key() + "=" + k.value());
                continue;
            }
            try {
                cache.put(k.key(), switch (k.type()) {
                    case 0 -> Integer.valueOf(k.value());
                    case 2 -> Boolean.valueOf(k.value());
                    case 3 -> Long.valueOf(k.value());
                    default -> k.value();
                });
            } catch (NumberFormatException e) {
                Map<String, Object> row = new LinkedHashMap<>();
                row.put("type", k.type());
                row.put("key", k.key());
                row.put("value", k.value());
                badCache.add(row);
            }
        }
        if (!mutes.isEmpty()) {
            warnings.add("ignored: the source's mutes " + mutes);
        }
        if (!badCache.isEmpty()) {
            leftovers.put("player_cache", badCache);
            warnings.add("cache values that do not parse as their type kept aside: " + badCache.size());
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        for (int[] q : a.quests()) {
            quests.put(q[0], q[1]);
        }
        List<CharacterRow.Friend> friends = new ArrayList<>();
        for (UpstreamAccount.Friend f : a.friends()) {
            friends.add(new CharacterRow.Friend(f.hash(), f.name(), f.formerName()));
        }
        List<CharacterRow.Ignore> ignores = new ArrayList<>();
        for (UpstreamAccount.Ignore g : a.ignores()) {
            ignores.add(new CharacterRow.Ignore(g.hash(), g.formerHash()));
        }
        CharacterRow.IronMan ironMan = a.ironMan() == null ? null
                : new CharacterRow.IronMan(a.ironMan().mode(), a.ironMan().restriction(), a.ironMan().hcDeath());
        List<CharacterRow.Preset> presets = presets(a.bankPresets(), realm, leftovers, warnings);
        CharacterRow row = new CharacterRow(0, name, a.pass(), group, a.x(), a.y(), a.creationDate(), a.loginDate(),
                a.loginIp(), a.fatigue(), a.combatStyle(), a.questPoints(), level, max, xp, inventory, new ArrayList<>(worn.values()),
                bank, cache, quests, new TreeMap<>(a.npcKillCounts()),
                new CharacterRow.Appearance(a.hairColour(), a.topColour(), a.trouserColour(), a.skinColour(), a.headSprite(),
                        a.bodySprite(), a.male()),
                new CharacterRow.Counts(a.kills(), a.deaths(), a.npcKills()),
                new CharacterRow.Settings(a.blockChat(), a.blockPrivate(), a.blockTrade(), a.blockDuel(), a.cameraAuto(), a.oneMouse(),
                        a.soundOff()),
                ironMan, friends, ignores, presets);
        return new Translated(row, leftovers);
    }

    /**
     * The account's bank presets, as a world of the realm loads them (PlayerService.java:312-330); null when there are
     * none to carry. A realm without bank presets keeps the rows aside, as its worlds would never read them
     * (PlayerService.java:315); so does it a row that upstream's load could not read whole: a slot past the two presets
     * (BankPreset.java:18), bytes that end early or name an item the realm does not define, where upstream's read leaves
     * the slot empty and reads the next from the wrong byte (BankPreset.java:62-64).
     */
    private static List<CharacterRow.Preset> presets(List<Map<String, Object>> rows, Realm realm,
            Map<String, List<Map<String, Object>>> leftovers, List<String> warnings) {
        if (rows.isEmpty()) {
            return null;
        }
        if (!realm.bankPresets()) {
            leftovers.put("bankpresets", rows);
            warnings.add("bank presets kept aside: the realm has none (want_bank_presets)");
            return null;
        }
        List<CharacterRow.Preset> out = new ArrayList<>(CharacterRow.noPresets(Player.BANK_PRESETS));
        List<Map<String, Object>> unread = new ArrayList<>();
        List<String> why = new ArrayList<>();
        for (Map<String, Object> r : rows) {
            int slot = num(r, "slot");
            try {
                if (slot < 0 || slot >= Player.BANK_PRESETS) {
                    throw new IllegalArgumentException("past the " + Player.BANK_PRESETS + " presets");
                }
                out.set(slot, decodePreset(presetBytes(r.get("inventory")), presetBytes(r.get("equipment")), realm));
            } catch (IllegalArgumentException | java.nio.BufferUnderflowException e) {
                unread.add(r);
                why.add("preset " + slot + ": " + (e instanceof java.nio.BufferUnderflowException ? "its bytes end early" : e.getMessage()));
            }
        }
        if (!unread.isEmpty()) {
            leftovers.put("bankpresets", unread);
            warnings.add("bank presets that do not read kept aside: " + why);
        }
        return out;
    }

    /**
     * A preset column's bytes: a BLOB as is; hex text decoded, as a SQLite server writes it (SqliteGameDatabase.java:153-162),
     * inside the apostrophes its query's filling adds to a string (NamedParameterQuery.java:84-85), which the double quotes
     * around it keep as text (bank_presets.xml:7-8).
     */
    private static byte[] presetBytes(Object v) {
        return switch (v) {
            case null -> throw new IllegalArgumentException("no bytes");
            case byte[] b -> b;
            case String s -> {
                String hex = s.trim();
                if (hex.length() >= 2 && hex.startsWith("'") && hex.endsWith("'")) {
                    hex = hex.substring(1, hex.length() - 1);
                }
                try {
                    yield java.util.HexFormat.of().parseHex(hex);
                } catch (IllegalArgumentException e) {
                    throw new IllegalArgumentException("text that is not hex");
                }
            }
            default -> throw new IllegalArgumentException("bytes of type " + v.getClass().getSimpleName());
        };
    }

    /**
     * {@code BankPreset.loadFromByteData} (BankPreset.java:52-95): per inventory slot a byte -1 for none, else the item's
     * id in two bytes, its noted byte and, for a stack or a note, its amount; per equipment slot the same without the
     * noted byte, the amount for a stack. An amount not written is 1.
     */
    static CharacterRow.Preset decodePreset(byte[] inventory, byte[] equipment, Realm realm) {
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(inventory);
        List<CharacterRow.Slot> inv = new ArrayList<>();
        for (int i = 0; i < Player.INVENTORY_SIZE; i++) {
            int id = presetItem(b, realm);
            if (id >= 0) {
                boolean noted = b.get() == 1;
                inv.add(new CharacterRow.Slot(i, id, realm.stackable().test(id) || noted ? b.getInt() : 1, noted, false));
            }
        }
        b = java.nio.ByteBuffer.wrap(equipment);
        List<CharacterRow.Slot> eq = new ArrayList<>();
        for (int i = 0; i < Player.EQUIPMENT_SLOTS; i++) {
            int id = presetItem(b, realm);
            if (id >= 0) {
                eq.add(new CharacterRow.Slot(i, id, realm.stackable().test(id) ? b.getInt() : 1, false, false));
            }
        }
        return new CharacterRow.Preset(inv, eq);
    }

    /** A preset slot's item id, or -1 for an empty slot (a first byte of -1, BankPreset.java:57-60). */
    private static int presetItem(java.nio.ByteBuffer b, Realm realm) {
        byte high = b.get();
        if (high == -1) {
            return -1;
        }
        int id = (high << 8) & 0xFF00 | b.get() & 0xFF;
        if (!realm.itemDefined().test(id)) {
            throw new IllegalArgumentException("item " + id + " has no definition in the realm");
        }
        return id;
    }

    /** The import's writes, in the caller's transaction: account id, character id, import id. */
    private long[] write(Connection c, ImportPolicy.Candidate cand, UpstreamAccount a, String name, Source source,
            ImportPolicy.Sanctions s, String realm, Translated t, ImportPolicy.MarketDecision market, boolean recovery,
            List<String> warnings, List<Message> news) throws SQLException, Refused {
        // Imports of one account wait for each other here, so the second reads the first's row once it commits.
        try (PreparedStatement p = c.prepareStatement("SELECT pg_advisory_xact_lock(hashtextextended(lower(?) || '#' || ?, 0))")) {
            p.setString(1, cand.sourceServer());
            p.setLong(2, cand.sourceAccount());
            p.execute();
        }
        Optional<PriorImport> prior = prior(c, cand);
        if (prior.isPresent()) {
            throw repeat(prior.get());
        }
        long hash = Logins.usernameToHash(name);
        Holder holder = holder(c, name, hash);
        if (holder != null) {
            throw new Refused("name", name + " is taken");
        }
        // The account's rank is the group hook's answer; its ban and mutes stay none, the source's being ignored.
        long account = PgCharacterStore.insertAccount(c, name, hash, a.pass(), t.row().groupId(), a.creationDate(), a.creationIp());
        boolean renamed = !name.equals(a.username());
        accountExtras(c, account, a.salt(), renamed ? a.username() : a.formerName());
        int ord = nextFormerOrd(c, account);
        List<UpstreamAccount.FormerName> formerNames = new ArrayList<>(a.formerNames());
        if (renamed) {
            // UsernameChangeType's VOLUNTARY, or CAPITALIZATION when only the case changed (UsernameChangeType.java:6-13).
            int type = name.equalsIgnoreCase(a.username()) ? 2 : 0;
            formerNames.add(new UpstreamAccount.FormerName(a.username(), type, source.exportedAt() / 1000, "import",
                    "named " + name + " on import from " + source.server()));
            warnings.add("imported as " + name);
        }
        for (UpstreamAccount.FormerName f : formerNames) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO account_former_names (account_id, ord, former_name, change_type,"
                    + " changed_ws, changed_by, reason) VALUES (?, ?, ?, ?, ?, ?, ?)")) {
                p.setLong(1, account);
                p.setInt(2, ord++);
                p.setString(3, f.name());
                p.setInt(4, f.changeType());
                p.setLong(5, f.time());
                p.setString(6, f.whoChanged());
                p.setString(7, f.reason());
                p.executeUpdate();
            }
        }
        CharacterRow r = t.row();
        short realmId = PgCharacterStore.realmId(c, realm);
        // The character's row and the account's socials: a friend named twice kept once, at its first place; the ignores as
        // the source lists them, a repeated hash included, as upstream's list keeps one (Social.java:39-42).
        long character = PgCharacterStore.insertCharacter(c, account, realmId, r, true, keys);
        // Its character in every other realm, as an account made there is made with it.
        news.addAll(PgCharacterStore.newCharacters(c, account, keys));
        Map<String, List<Map<String, Object>>> leftovers = new LinkedHashMap<>(t.leftovers());
        if (recovery) {
            security(c, account, a.username(), a.security(), leftovers, warnings);
        }
        if (market instanceof ImportPolicy.MarketDecision.Carry) {
            AuctionStore.Answer carried = carryMarket(c, realmId, a, character, accountName(c, account), leftovers, warnings);
            if (!carried.auctions().isEmpty() || !carried.claims().isEmpty()) {
                news.add(fastrsc.backbone.store.AuctionOps.rows(realm, carried));
            }
        } else if (market instanceof ImportPolicy.MarketDecision.Drop) {
            warnings.add("dropped: " + a.auctions().size() + " auctions, " + a.expiredAuctions().size() + " auction claims");
        }
        if (!leftovers.isEmpty()) {
            warnings.add("kept aside: " + leftovers.keySet());
        }
        long importId = record(c, cand, a, source, s, realm, account, character, "imported", null, ImportReport.Entry.text(warnings));
        try (PreparedStatement p = c.prepareStatement("UPDATE imports SET account_made = true WHERE id = ?")) {
            p.setLong(1, importId);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement(
                "INSERT INTO import_leftovers (import_id, source_table, row_data) VALUES (?, ?, ?::jsonb)")) {
            int rows = 0;
            for (Map.Entry<String, List<Map<String, Object>>> e : leftovers.entrySet()) {
                for (Map<String, Object> row : e.getValue()) {
                    p.setLong(1, importId);
                    p.setString(2, e.getKey());
                    p.setString(3, Json.object(row));
                    p.addBatch();
                    rows++;
                }
            }
            if (rows > 0) {
                p.executeBatch();
            }
        }
        return new long[] {account, character, importId};
    }

    /**
     * The account's recovery rows, the source player's alone, as the account is made for it: the recovery questions with
     * the two passwords before the current one, and their pending change ({@code account_recovery}), the answers and the
     * passwords as stored, hashed with the source's salt, which the account's user keeps; the contact details; the
     * recovery attempts in their order, so the newest is the one {@code players.lastRecoveryTryId} names; and the security
     * change rows in their order, as world 0's, the importer's, since no world of the deployment wrote them. A change of
     * an event upstream does not write is kept aside.
     */
    private static void security(Connection c, long account, String sourceName, UpstreamAccount.Security s,
            Map<String, List<Map<String, Object>>> leftovers, List<String> warnings) throws SQLException {
        for (UpstreamAccount.Recovery r : java.util.Arrays.asList(s.recovery(), s.pendingRecovery())) {
            if (r == null) {
                continue;
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO account_recovery (account_id, pending, questions, answers, set_ws,"
                    + " set_ip, previous_pass, earlier_pass) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")) {
                p.setLong(1, account);
                p.setBoolean(2, r == s.pendingRecovery());
                p.setArray(3, c.createArrayOf("text", r.questions().toArray()));
                p.setArray(4, c.createArrayOf("text", r.answers().toArray()));
                p.setLong(5, r.dateSet());
                p.setString(6, r.ipSet());
                // A password never set reads as none: no stored password matches it (Logins.checkPassword).
                p.setString(7, r.previousPass() == null ? "" : r.previousPass());
                p.setString(8, r.earlierPass() == null ? "" : r.earlierPass());
                p.executeUpdate();
            }
        }
        UpstreamAccount.ContactDetails d = s.contactDetails();
        if (d != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO account_contact_details (account_id, full_name, zip_code, country,"
                    + " email, modified_ws, ip) VALUES (?, ?, ?, ?, ?, ?, ?)")) {
                p.setLong(1, account);
                p.setString(2, d.fullName());
                p.setString(3, d.zipCode());
                p.setString(4, d.country());
                p.setString(5, d.email());
                p.setLong(6, d.dateModified());
                p.setString(7, d.ip());
                p.executeUpdate();
            }
        }
        for (UpstreamAccount.RecoveryAttempt at : s.attempts()) {
            try (PreparedStatement p = c.prepareStatement(
                    "INSERT INTO account_recovery_attempts (account_id, username, at_ws, ip) VALUES (?, ?, ?, ?)")) {
                p.setLong(1, account);
                p.setString(2, at.username());
                p.setLong(3, at.time());
                p.setString(4, at.ip());
                p.executeUpdate();
            }
        }
        int rewritten = 0;
        List<Map<String, Object>> unknown = new ArrayList<>();
        for (UpstreamAccount.SecurityChange ch : s.changes()) {
            if (!List.of(CharacterStore.SecurityChange.PASSWORD, CharacterStore.SecurityChange.RECOVERY,
                    CharacterStore.SecurityChange.CONTACT).contains(ch.event())) {
                Map<String, Object> row = new LinkedHashMap<>();
                row.put("eventAlias", ch.event());
                row.put("date", ch.date());
                row.put("ip", ch.ip());
                row.put("message", ch.message());
                unknown.add(row);
                continue;
            }
            String message = securityMessage(ch.event(), ch.message(), sourceName);
            if (!message.equals(ch.message())) {
                rewritten++;
            }
            try (PreparedStatement p = c.prepareStatement(
                    "INSERT INTO account_security_changes (account_id, world, event, at_ws, ip, message) VALUES (?, 0, ?, ?, ?, ?)")) {
                p.setLong(1, account);
                p.setString(2, ch.event());
                p.setLong(3, ch.date());
                p.setString(4, ch.ip());
                p.setString(5, message);
                p.executeUpdate();
            }
        }
        if (rewritten > 0) {
            warnings.add("security changes: " + rewritten + " messages carried without the hashes they held (U113)");
        }
        if (!unknown.isEmpty()) {
            leftovers.put("player_security_changes", unknown);
            warnings.add("security changes of an event upstream does not write kept aside: " + unknown.size());
        }
    }

    /**
     * A security change's message as the account keeps it: a password change's is "Password changed", one by recovery
     * "(@Recovery) Password changed", and a recovery questions set that lists its questions and their answers' hashes names
     * the account ({@code sourceName}) instead; any other is kept as it stands. A deliberate deviation (design §2, U113).
     */
    static String securityMessage(String event, String message, String sourceName) {
        if (event.equals(CharacterStore.SecurityChange.PASSWORD)) {
            return message.startsWith("(@Recovery)") ? "(@Recovery) Password changed" : "Password changed";
        }
        if (event.equals(CharacterStore.SecurityChange.RECOVERY) && message.startsWith("Added questions/answers {(")) {
            return "Added questions/answers {" + sourceName + "}";
        }
        return message;
    }

    /** What {@code s} holds, for the report: "recovery questions, their pending change, contact details, 2 recovery attempts, ...". */
    private static String securityRows(UpstreamAccount.Security s) {
        List<String> out = new ArrayList<>();
        if (s.recovery() != null) {
            out.add("recovery questions");
        }
        if (s.pendingRecovery() != null) {
            out.add("a pending change of them");
        }
        if (s.contactDetails() != null) {
            out.add("contact details");
        }
        if (!s.attempts().isEmpty()) {
            out.add(s.attempts().size() + " recovery attempts");
        }
        if (!s.changes().isEmpty()) {
            out.add(s.changes().size() + " security changes");
        }
        return String.join(", ", out);
    }

    /**
     * {@link ImportPolicy.MarketDecision.Bank}: into {@code bank}, in id order, each listing still on sale's unsold items
     * ({@code sold-out} 0, MySqlQueries.java:210-211, a cancel setting it too, :205) and then each claim not collected
     * ({@code claimed} 0, :200-201), each as {@code Bank.add} puts an item (Bank.java:44-133): onto the first stack of
     * its id below 2³¹−1, the overflow a stack of its own, a new stack only while the bank holds fewer than the realm's
     * stacks. What does not fit is kept aside; the source's rows are kept aside whole.
     */
    private static void bankTheMarket(UpstreamAccount a, Realm realm, List<CharacterRow.Slot> bank,
            Map<String, List<Map<String, Object>>> leftovers, List<String> warnings) {
        List<String> returned = new ArrayList<>();
        List<Map<String, Object>> unplaced = new ArrayList<>();
        for (Map<String, Object> r : a.auctions()) {
            int left = num(r, "amount_left");
            if (num(r, "sold-out") == 0 && left > 0) {
                String from = "auction " + num(r, "auctionid");
                returned.add(from + ": " + left + " x item " + num(r, "itemid") + " unsold");
                bankAdd(bank, num(r, "itemid"), left, realm.maxBankSize(), from, unplaced);
            }
        }
        for (Map<String, Object> r : a.expiredAuctions()) {
            int amount = num(r, "item_amount");
            if (num(r, "claimed") == 0 && amount > 0) {
                String from = "claim " + num(r, "claim_id");
                returned.add(from + ": " + amount + " x item " + num(r, "item_id") + " (" + String.valueOf(r.getOrDefault("explanation", "")).trim()
                        + ")");
                bankAdd(bank, num(r, "item_id"), amount, realm.maxBankSize(), from, unplaced);
            }
        }
        if (!a.auctions().isEmpty()) {
            leftovers.put("auctions", a.auctions());
        }
        if (!a.expiredAuctions().isEmpty()) {
            leftovers.put("expired_auctions", a.expiredAuctions());
        }
        warnings.add("auction house: " + (returned.isEmpty() ? "nothing unsold or uncollected" : "returned to the bank " + returned)
                + "; the source's " + a.auctions().size() + " listings and " + a.expiredAuctions().size() + " claims kept aside");
        if (!unplaced.isEmpty()) {
            leftovers.put("auction_returns", unplaced);
            warnings.add("auction house: did not fit the bank of " + realm.maxBankSize() + " stacks, kept aside: "
                    + unplaced.stream().map(r -> r.get("from") + " " + r.get("amount") + " x item " + r.get("item_id")).toList());
        }
    }

    /** {@code Bank.add(new Item(id, amount))} (Bank.java:44-133) on {@code bank}; what it refuses goes to {@code unplaced}. */
    private static void bankAdd(List<CharacterRow.Slot> bank, int id, int amount, int maxBankSize, String from,
            List<Map<String, Object>> unplaced) {
        int at = -1;
        for (int i = 0; i < bank.size(); i++) {
            if (bank.get(i).id() == id && bank.get(i).amount() != Integer.MAX_VALUE) {
                at = i;
                break;
            }
        }
        if (at < 0) {
            if (bank.size() >= maxBankSize) {
                Map<String, Object> r = new LinkedHashMap<>();
                r.put("from", from);
                r.put("item_id", id);
                r.put("amount", amount);
                unplaced.add(r);
                return;
            }
            bank.add(new CharacterRow.Slot(bank.size(), id, amount, false, false));
            return;
        }
        CharacterRow.Slot s = bank.get(at);
        int room = Integer.MAX_VALUE - s.amount();
        if (room >= amount) {
            bank.set(at, new CharacterRow.Slot(s.slot(), id, s.amount() + amount, s.noted(), false));
        } else {
            // The full stack's overflow makes a second stack whatever the bank's size (Bank.java:111-120).
            bank.set(at, new CharacterRow.Slot(s.slot(), id, Integer.MAX_VALUE, s.noted(), false));
            bank.add(new CharacterRow.Slot(bank.size(), id, amount - room, false, false));
        }
    }

    private static Map<String, Object> row(String k1, Object v1, String k2, Object v2) {
        Map<String, Object> m = new LinkedHashMap<>();
        m.put(k1, v1);
        m.put(k2, v2);
        return m;
    }

    private static Refused repeat(PriorImport p) {
        return new Refused("repeat", "imported before, as import " + p.importId() + " into " + p.realm() + ": one import per source character");
    }

    /** An earlier import of the same upstream account, which refuses this one. */
    record PriorImport(long importId, String realm, long accountId, long characterId, long exportedAt) {}

    /** The earlier import of the candidate's account, read outside any import's transaction. */
    Optional<PriorImport> priorImport(ImportPolicy.Candidate cand) {
        return db.tx(c -> prior(c, cand));
    }

    private static Optional<PriorImport> prior(Connection c, ImportPolicy.Candidate cand) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT i.id, r.name, i.account_id, i.character_id, i.exported_ms FROM imports i"
                + " LEFT JOIN realms r ON r.id = i.realm WHERE lower(i.source_server) = lower(?) AND i.source_account = ?"
                + " AND i.outcome = 'imported'")) {
            p.setString(1, cand.sourceServer());
            p.setLong(2, cand.sourceAccount());
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? Optional.of(new PriorImport(rs.getLong(1), rs.getString(2), rs.getLong(3), rs.getLong(4), rs.getLong(5)))
                        : Optional.empty();
            }
        }
    }

    private record Holder(long id, String username) {}

    /** The account holding the name or its hash anywhere in the deployment, as a registration's test reads it; null for none. */
    private static Holder holder(Connection c, String username, long hash) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(
                "SELECT id, username FROM accounts WHERE lower(username) = lower(?) OR username_hash = ?")) {
            p.setString(1, username);
            p.setLong(2, hash);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? new Holder(rs.getLong(1), rs.getString(2)) : null;
            }
        }
    }

    /** The legacy salt every password check takes, and the former name friends lists show beside the name. */
    private static void accountExtras(Connection c, long account, String salt, String formerName) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET former_name = ? WHERE id = ?")) {
            p.setString(1, formerName == null ? "" : formerName);
            p.setLong(2, account);
            p.executeUpdate();
        }
        // The import made the account's user with it: the salt is its password's.
        try (PreparedStatement p = c.prepareStatement("UPDATE users SET password_salt = ? WHERE id = (SELECT user_id FROM accounts WHERE id = ?)")) {
            p.setString(1, salt);
            p.setLong(2, account);
            p.executeUpdate();
        }
    }

    private static int nextFormerOrd(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT coalesce(max(ord) + 1, 0) FROM account_former_names WHERE account_id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getInt(1);
            }
        }
    }

    private static String accountName(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT username FROM accounts WHERE id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getString(1);
            }
        }
    }

    /**
     * {@link ImportPolicy.MarketDecision.Carry}: into the realm's auction house, which every world of the realm serves,
     * under the realm's next ids ({@code auction_book}), the rows announced to its worlds with the import.
     * <ul>
     *   <li>Each listing still on sale ({@code sold-out} 0, MySqlQueries.java:210-211) with something left becomes the
     *       character's, with its amount, what is left of it, its price (for the whole of what is left,
     *       BuyMarketItemTask.java:52-53, :101), its buyers, and its time, epoch seconds as a live world's clock counts them.
     *   <li>Each claim not collected ({@code claimed} 0, :200-201) becomes the character's to collect.
     *   <li>A sold-out or cancelled listing has nothing left to sell (a cancel's items are its claim,
     *       CancelMarketItemTask.java:52-56), and a collected claim nothing left to give: those stay with the source's
     *       rows, kept aside whole.
     * </ul>
     */
    private static AuctionStore.Answer carryMarket(Connection c, short realmId, UpstreamAccount a, long character, String seller,
            Map<String, List<Map<String, Object>>> leftovers, List<String> warnings) throws SQLException, Refused {
        if (character > Integer.MAX_VALUE) {
            throw new Refused("market", "character " + character + " is past the auction house's int ids");
        }
        List<Map<String, Object>> onSale = new ArrayList<>();
        for (Map<String, Object> r : a.auctions()) {
            // An unsold row with nothing left is a sold-out one upstream never marked: nothing to carry.
            if (num(r, "sold-out") == 0 && num(r, "amount_left") > 0) {
                onSale.add(r);
            }
        }
        List<Map<String, Object>> uncollected = new ArrayList<>();
        for (Map<String, Object> r : a.expiredAuctions()) {
            if (num(r, "claimed") == 0) {
                uncollected.add(r);
            }
        }
        int[] ids = fastrsc.backbone.store.AuctionOps.nextIds(c, realmId, onSale.size(), uncollected.size());
        List<String> carried = new ArrayList<>();
        List<AuctionStore.Auction> auctions = new ArrayList<>();
        int auctionId = ids[0];
        for (Map<String, Object> r : onSale) {
            AuctionStore.Auction row = new AuctionStore.Auction(auctionId, num(r, "itemid"), num(r, "amount"), num(r, "amount_left"),
                    num(r, "price"), (int) character, seller, String.valueOf(r.getOrDefault("buyer_info", "")), false, false,
                    Long.parseLong(String.valueOf(r.getOrDefault("time", "0")).trim()), 1);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO auctions (realm, id, item_id, amount, amount_left, price, seller,"
                    + " seller_name, buyers, sold_out, cancelled, time_ws, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, false, false, ?, ?)")) {
                p.setShort(1, realmId);
                p.setInt(2, row.id());
                p.setInt(3, row.itemId());
                p.setInt(4, row.amount());
                p.setInt(5, row.amountLeft());
                p.setInt(6, row.price());
                p.setInt(7, row.seller());
                p.setString(8, row.sellerName());
                p.setString(9, row.buyers());
                p.setLong(10, row.time());
                p.setInt(11, row.version());
                p.executeUpdate();
            }
            auctions.add(row);
            carried.add("auction " + num(r, "auctionid") + " as " + auctionId + ": " + num(r, "amount_left") + " x item "
                    + num(r, "itemid") + " for " + num(r, "price"));
            auctionId++;
        }
        List<AuctionStore.Claim> claims = new ArrayList<>();
        int claimId = ids[1];
        for (Map<String, Object> r : uncollected) {
            AuctionStore.Claim k = new AuctionStore.Claim(claimId, (int) character, num(r, "item_id"), num(r, "item_amount"),
                    Long.parseLong(String.valueOf(r.getOrDefault("time", "0")).trim()),
                    Long.parseLong(String.valueOf(r.getOrDefault("claim_time", "0")).trim()), false,
                    String.valueOf(r.getOrDefault("explanation", " ")), 1);
            fastrsc.backbone.store.AuctionOps.insertClaim(c, realmId, k);
            claims.add(k);
            carried.add("claim " + num(r, "claim_id") + " as " + claimId + ": " + num(r, "item_amount") + " x item " + num(r, "item_id"));
            claimId++;
        }
        if (!a.auctions().isEmpty()) {
            leftovers.put("auctions", a.auctions());
        }
        if (!a.expiredAuctions().isEmpty()) {
            leftovers.put("expired_auctions", a.expiredAuctions());
        }
        warnings.add("auction house: " + (carried.isEmpty() ? "nothing on sale or uncollected" : "carried " + carried) + "; the source's "
                + a.auctions().size() + " listings and " + a.expiredAuctions().size() + " claims kept aside");
        return new AuctionStore.Answer(auctions, claims);
    }

    private static int num(Map<String, Object> r, String column) {
        Object v = r.get(column);
        return v == null ? 0 : v instanceof Number n ? n.intValue() : Integer.parseInt(v.toString().trim());
    }

    private ImportReport.Entry refuse(ImportPolicy.Candidate cand, UpstreamAccount a, Source source, ImportPolicy.Sanctions s,
            String realm, String hook, String why) {
        String knownRealm = realm != null && realms.containsKey(realm) ? realm : null;
        long importId = db.tx(c -> record(c, cand, a, source, s, knownRealm, 0, 0, "refused", hook, why));
        return new ImportReport.Entry(cand, ImportReport.Outcome.REFUSED, hook, why, realm, 0, 0, importId, List.of());
    }

    private static long record(Connection c, ImportPolicy.Candidate cand, UpstreamAccount a, Source source, ImportPolicy.Sanctions s,
            String realm, long account, long character, String outcome, String hook, String report) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO imports (source_kind, source_server, source_account, source_username,"
                + " exported_ms, signed, realm, account_id, character_id, outcome, hook, report, source_banned, source_muted,"
                + " source_offences) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id")) {
            p.setString(1, source.kind());
            p.setString(2, source.server());
            p.setLong(3, a.id());
            p.setString(4, a.username());
            p.setLong(5, source.exportedAt());
            p.setBoolean(6, source.signed());
            if (realm == null) {
                p.setNull(7, java.sql.Types.SMALLINT);
            } else {
                p.setShort(7, PgCharacterStore.realmId(c, realm));
            }
            if (account > 0) {
                p.setLong(8, account);
                p.setLong(9, character);
            } else {
                p.setNull(8, java.sql.Types.BIGINT);
                p.setNull(9, java.sql.Types.BIGINT);
            }
            p.setString(10, outcome);
            p.setString(11, hook);
            p.setString(12, report);
            p.setString(13, s.banned());
            p.setString(14, s.muted());
            p.setInt(15, s.offences());
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /** Just enough JSON for a leftover row: numbers, text, booleans, bytes as base64, null. */
    static final class Json {
        private Json() {}

        static String object(Map<String, Object> row) {
            StringBuilder b = new StringBuilder("{");
            boolean first = true;
            for (Map.Entry<String, Object> e : row.entrySet()) {
                if (!first) {
                    b.append(',');
                }
                first = false;
                string(b, e.getKey());
                b.append(':');
                Object v = e.getValue();
                switch (v) {
                    case null -> b.append("null");
                    case Number n -> b.append(n);
                    case Boolean bool -> b.append(bool);
                    case byte[] bytes -> string(b, "base64:" + Base64.getEncoder().encodeToString(bytes));
                    default -> string(b, v.toString());
                }
            }
            return b.append('}').toString();
        }

        private static void string(StringBuilder b, String s) {
            b.append('"');
            for (int i = 0; i < s.length(); i++) {
                char ch = s.charAt(i);
                switch (ch) {
                    case '"' -> b.append("\\\"");
                    case '\\' -> b.append("\\\\");
                    default -> {
                        if (ch < 0x20) {
                            b.append(String.format("\\u%04x", (int) ch));
                        } else {
                            b.append(ch);
                        }
                    }
                }
            }
            b.append('"');
        }
    }
}
