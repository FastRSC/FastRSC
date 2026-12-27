package fastrsc.sandbox;

import fastrsc.server.market.AuctionStore;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.persist.WorldStore;
import fastrsc.server.social.Backbone;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;

/** A world's characters held in memory, as many as its host keeps it for. */
final class MemoryStore implements WorldStore {

    /** {@code CharacterRows.NEW_APPEARANCE}, the backbone's. */
    private static final CharacterRow.Appearance NEW_APPEARANCE = new CharacterRow.Appearance(2, 8, 14, 0, 1, 2, true);

    private final Map<String, CharacterRow> rows = new LinkedHashMap<>();
    private long nextId = 1;

    /** Each account's state, which an account change writes and a save of its character leaves as it is. */
    private final Map<String, AccountState> accounts = new LinkedHashMap<>();

    /** Each account's hosted bot's token, by its SHA-256 (docs/hosted-engine.md §4): no lapse in a world this short. */
    private final Map<String, byte[]> hosted = new LinkedHashMap<>();

    @Override
    public CompletableFuture<Optional<CharacterRow>> load(String username) {
        CharacterRow r = rows.get(username.toLowerCase(Locale.ROOT));
        return CompletableFuture.completedFuture(Optional.ofNullable(r == null ? null : withAccount(r)));
    }

    /** {@code r} with its account's state. */
    private CharacterRow withAccount(CharacterRow r) {
        AccountState a = accounts.get(r.username().toLowerCase(Locale.ROOT));
        if (a == null) {
            return r;
        }
        return new CharacterRow(r.id(), r.username(), r.password(), a.rank(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), r.expCaps(), a.version(), a.banned(), a.flags(), r.recoveryChangeSet(), r.socials());
    }

    /**
     * The change's rank, ban and flags written, the version moved on, as the deployment's store writes an account's row
     * (AccountRows.change): no staff rows, sessions or other worlds here, so a change is made or finds no account.
     */
    @Override
    public CompletableFuture<ChangeOutcome> changeAccount(AccountChange change, Runnable outOfReach) {
        CharacterRow r = rows.get(change.username().toLowerCase(Locale.ROOT));
        if (r == null) {
            return CompletableFuture.completedFuture(new ChangeOutcome(Changed.NO_ACCOUNT, null, null, 0, 0));
        }
        String key = r.username().toLowerCase(Locale.ROOT);
        AccountState was = accounts.getOrDefault(key, new AccountState(r.id(), r.username(), "", r.groupId(), r.accountVersion(),
                r.accountBanned(), r.userFlags() == null ? UserFlags.NONE : r.userFlags()));
        UserFlags flags = was.flags();
        for (FlagChange k : change.flags()) {
            Object had = flags.get(k.flag());
            boolean writes = switch (k.mode()) {
                case SET -> true;
                case UPDATE -> had != null;
                case SET_IF -> java.util.Objects.equals(had, k.expected());
            };
            if (writes) {
                flags = flags.with(k.flag(), k.value());
            }
        }
        AccountState now = new AccountState(was.id(), was.username(), was.formerName(), change.rank() != null ? change.rank() : was.rank(),
                was.version() + 1, change.banned() != null ? change.banned() : was.banned(), flags);
        accounts.put(key, now);
        return CompletableFuture.completedFuture(new ChangeOutcome(Changed.MADE, was, now, 0, 0));
    }

    /**
     * Holds {@code c} as a save of it would have left it, in place of any character of its name: a new character's
     * stats but for {@code c}'s levels, each at the experience its level starts at, and its items, a worn one in the
     * equipment tab on a world with one ({@code equipmentTab}), else wielded in the inventory, and its quest stages with
     * the {@code questPoints} they give, as a save stores them.
     */
    void put(Character c, fastrsc.server.login.SkillTable skills, boolean equipmentTab, int questPoints) {
        int[] level = skills.minLevels().clone();
        int[] xp = skills.newXp();
        for (Map.Entry<Integer, Integer> e : c.levels().entrySet()) {
            level[e.getKey()] = e.getValue();
            xp[e.getKey()] = fastrsc.server.login.SkillTable.experienceForLevel(e.getValue());
        }
        List<Character.Item> carried = new ArrayList<>();
        List<Character.Item> worn = new ArrayList<>();
        for (Character.Item i : c.inventory()) {
            (equipmentTab && i.wielded() ? worn : carried).add(i);
        }
        List<CharacterRow.Slot> inventory = slots(carried);
        List<CharacterRow.Slot> equipment = slots(worn);
        List<CharacterRow.Slot> bank = slots(c.bank());
        // Logged in before, so that its login is no new character's, which the world would move and kit out.
        CharacterRow row = new CharacterRow(nextId++, c.username(), c.password(), c.group(), c.x(), c.y(), 1, 1, "0.0.0.0", 0, 0, questPoints,
                level, level.clone(), CharacterRow.xp(xp), inventory, equipment, bank, new TreeMap<>(), new LinkedHashMap<>(c.quests()),
                new LinkedHashMap<>(), NEW_APPEARANCE, new CharacterRow.Counts(0, 0, 0), CharacterRow.Settings.DEFAULT, null, List.of(),
                List.of(), CharacterRow.noPresets(fastrsc.server.model.player.Player.BANK_PRESETS), null);
        rows.put(c.username().toLowerCase(Locale.ROOT), row);
    }

    private static List<CharacterRow.Slot> slots(List<Character.Item> items) {
        List<CharacterRow.Slot> out = new ArrayList<>();
        for (Character.Item i : items) {
            out.add(new CharacterRow.Slot(out.size(), i.id(), i.amount(), false, i.wielded()));
        }
        return out;
    }

    @Override
    public CompletableFuture<CharacterRow> create(NewCharacter n) {
        CharacterRow row = new CharacterRow(nextId++, n.username(), n.password(), n.groupId(), n.x(), n.y(), n.createdAt(), n.lastLogin(),
                n.lastIp(), 0, 0, 0, n.level().clone(), n.level().clone(), CharacterRow.xp(n.xp()), List.of(), List.of(), List.of(),
                new TreeMap<>(), new LinkedHashMap<>(), new LinkedHashMap<>(), NEW_APPEARANCE, new CharacterRow.Counts(0, 0, 0),
                CharacterRow.Settings.DEFAULT, null, List.of(), List.of(), CharacterRow.noPresets(fastrsc.server.model.player.Player.BANK_PRESETS),
                null);
        rows.put(n.username().toLowerCase(Locale.ROOT), row);
        return CompletableFuture.completedFuture(row);
    }

    @Override
    public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
        return CompletableFuture.completedFuture(0);
    }

    @Override
    public CompletableFuture<List<String>> usernames() {
        List<String> out = new ArrayList<>();
        for (CharacterRow r : rows.values()) {
            out.add(r.username());
        }
        return CompletableFuture.completedFuture(out);
    }

    @Override
    public CompletableFuture<List<Backbone.Account>> accounts() {
        List<Backbone.Account> out = new ArrayList<>();
        for (CharacterRow r : rows.values()) {
            out.add(new Backbone.Account(r.username(), "", r.groupId()));
        }
        return CompletableFuture.completedFuture(out);
    }

    @Override
    public CompletableFuture<Void> save(CharacterRow row) {
        rows.put(row.username().toLowerCase(Locale.ROOT), withAccount(row));
        return CompletableFuture.completedFuture(null);
    }

    /** The character's tile, the rest of its row as stored, as the deployment's store moves one (PgCharacterStore). */
    @Override
    public CompletableFuture<Void> moveCharacter(String username, long characterId, int x, int y) {
        rows.computeIfPresent(username.toLowerCase(Locale.ROOT), (k, r) -> r.id() != characterId ? r
            : new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), x, y, r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials()));
        return CompletableFuture.completedFuture(null);
    }

    @Override
    public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
        return CompletableFuture.completedFuture(null);
    }

    @Override
    public CompletableFuture<AuctionStore.Tables> loadAuctions() {
        return CompletableFuture.completedFuture(new AuctionStore.Tables(List.of(), List.of()));
    }

    @Override
    public AuctionStore.Submitted auction(AuctionStore.Op op, List<fastrsc.server.persist.CharacterStore.ToSave> rows) {
        throw new UnsupportedOperationException("the sandbox has no auction house");
    }

    @Override
    public CompletableFuture<Boolean> auctionLanded(long characterId, long key) {
        return CompletableFuture.completedFuture(false);
    }

    /**
     * The account and its login data, and whether {@code token} is the account's hosted bot's token where the login is a
     * hosted seat's, which no other token opens. A deliberate deviation (design §2, D-hosted-engine).
     */
    @Override
    public CompletableFuture<Optional<ForLogin>> loadForLogin(String username, byte[] token, boolean hostedSeat) {
        String key = username.toLowerCase(Locale.ROOT);
        CharacterRow r = rows.get(key);
        if (r == null) {
            return CompletableFuture.completedFuture(Optional.empty());
        }
        boolean opens = hostedSeat && token != null && java.util.Arrays.equals(token, hosted.get(key));
        return CompletableFuture.completedFuture(Optional.of(new ForLogin(withAccount(r), new LoginData(r.password(), "", 0), opens)));
    }

    /** Keeps {@code token} as the account's hosted bot's token: false for no such account. */
    @Override
    public CompletableFuture<Boolean> keepHostedToken(String username, String token, long unusedMs, long idleMs) {
        String key = username.toLowerCase(Locale.ROOT);
        if (!rows.containsKey(key)) {
            return CompletableFuture.completedFuture(false);
        }
        hosted.put(key, fastrsc.server.login.SessionTokens.digest(token));
        return CompletableFuture.completedFuture(true);
    }

    @Override
    public CompletableFuture<Optional<LoginData>> loginData(String username) {
        CharacterRow r = rows.get(username.toLowerCase(Locale.ROOT));
        return CompletableFuture.completedFuture(r == null ? Optional.empty() : Optional.of(new LoginData(r.password(), "", 0)));
    }

    @Override
    public CompletableFuture<Optional<FormerNameChange>> involuntaryChange(String attempted) {
        return CompletableFuture.completedFuture(Optional.empty());
    }

    @Override
    public CompletableFuture<Optional<FormerNameLogin>> loginDataByFormerName(String formerName) {
        return CompletableFuture.completedFuture(Optional.empty());
    }

    @Override
    public CompletableFuture<Void> stampLogin(long id, long loginDateSec, String ip) {
        return CompletableFuture.completedFuture(null);
    }

    @Override
    public CompletableFuture<Void> saveCache(long id, Map<String, Object> cache) {
        return CompletableFuture.completedFuture(null);
    }

    @Override
    public CompletableFuture<Boolean> insertLoginAttempt(long playerId, String ip, long timeSec, int clientVersion, String nonce) {
        return CompletableFuture.completedFuture(true);
    }

    @Override
    public CompletableFuture<Optional<PlayerIps>> playerIps(String username) {
        return CompletableFuture.completedFuture(Optional.of(new PlayerIps("127.0.0.1", "127.0.0.1")));
    }

    @Override
    public void close() {}
}
