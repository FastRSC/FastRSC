package fastrsc.server.persist;

import fastrsc.server.CheckResult;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;

/**
 * Where characters persist. Every call runs off the game thread and completes later; a world applies
 * the result between ticks (in test mode it waits there for it, so a load or save always lands at a
 * tick boundary).
 */
public interface CharacterStore extends AutoCloseable {

    /**
     * A default no world reaches: every world boots on the deployment's store (PgCharacterStore), which does
     * {@code what}; only a test's store does without it.
     */
    private static <T> CompletableFuture<T> unreachable(String what) {
        return CompletableFuture.failedFuture(new fastrsc.server.Unreachable("the deployment's store, every world's, " + what
                + "; a store without it is a test's"));
    }

    @CheckResult
    CompletableFuture<Optional<CharacterRow>> load(String username);

    @CheckResult
    CompletableFuture<CharacterRow> create(NewCharacter c);

    /**
     * {@code checkRecentlyRegistered}'s count (MySqlGameDatabase.java:495-510): the accounts made from the
     * IP since that game-time second, exclusive.
     */
    @CheckResult
    CompletableFuture<Integer> registeredSince(String ip, long sinceSec);

    /** Every stored username, in {@code String} order. */
    @CheckResult
    CompletableFuture<java.util.List<String>> usernames();

    /** Every account as the players table keeps it, its former name "" (no account is ever renamed), by id. */
    @CheckResult
    CompletableFuture<java.util.List<fastrsc.server.social.Backbone.Account>> accounts();

    /** Replaces the stored character with {@code row}, in one transaction. */
    @CheckResult
    CompletableFuture<Void> save(CharacterRow row);

    /** One skill's maximum of the character {@code id}, the rest of its row left as stored. */
    @CheckResult
    CompletableFuture<Void> saveMaxSkill(long id, int skill, int max);

    /**
     * The login stamp of the character {@code id}, {@code PlayerOnlineFlagQuery}'s {@code login_date} and {@code login_ip}
     * (PlayerOnlineFlagQuery.java:16-21): wall seconds and the client's IP, the rest of its row left as stored.
     */
    @CheckResult
    default CompletableFuture<Void> stampLogin(long id, long loginDateSec, String ip) {
        return unreachable("keeps login stamps");
    }

    /** The cache of the character {@code id} replaced with {@code cache}, the rest of its row left as stored. */
    @CheckResult
    default CompletableFuture<Void> saveCache(long id, java.util.Map<String, Object> cache) {
        return unreachable("keeps cache rows");
    }

    /**
     * The friends, ignores and four stored privacy settings (chat, private, trade, duel) of the character {@code id}
     * replaced with these, the rest of its row left as stored; the privacy settings of the account's characters in the
     * other realms with them. A store that keeps none apart writes them with the next save.
     */
    @CheckResult
    default CompletableFuture<Void> saveSocials(long id, java.util.List<CharacterRow.Friend> friends,
            java.util.List<CharacterRow.Ignore> ignores, int[] privacy) {
        return CompletableFuture.completedFuture(null);
    }

    /**
     * The session claim (design §8), once {@code loaded}'s password has checked: the character as stored when the
     * claim took hold, which the login goes on with, or empty while a claim of the identity is pending or joined on this
     * world, or held by any other ("already logged in"), deliberate deviations (design §2, U1, U2). A session this world
     * holds with nothing loaded for it, as a claim whose answer was lost leaves it, is taken again. By default every claim is
     * granted with the row it loaded. A store that holds sessions for several worlds refuses every save of a character
     * it holds no claim for, with {@link SessionLost}; one that keeps the deployment's users fails a claim with {@link
     * OnlineLimitReached} while the account's user has their online limit's characters logged in in its realm.
     */
    @CheckResult
    default CompletableFuture<Optional<CharacterRow>> claim(CharacterRow loaded) {
        return CompletableFuture.completedFuture(Optional.of(loaded));
    }

    /**
     * {@link #claim(CharacterRow)} for a login that is a map login ({@code viaMap}), a character played from the map, or
     * not: the session marked as held by one or not. One that keeps sessions for several worlds fails a claim with {@link
     * HeldByMap} while another world holds the session for a map login. A deliberate deviation (design §2, D-map-control).
     */
    @CheckResult
    default CompletableFuture<Optional<CharacterRow>> claim(CharacterRow loaded, boolean viaMap) {
        return claim(loaded);
    }

    /** The logout's final save and the session's release, in one transaction. */
    @CheckResult
    default CompletableFuture<Void> saveAndRelease(CharacterRow row) {
        return save(row);
    }

    /**
     * A save asked for: the logout's final one with {@code release}; with {@code periodic} the autosave interval's alone,
     * which a store may commit without waiting for its log's flush. Saves of one {@code group} other than 0 commit in
     * one transaction or, when the database is out of reach, not at all. {@code handovers} are what the character took
     * from others since its last save was taken: a store that keeps such rows writes them in this save's transaction, a
     * deliberate deviation (design §2, D-handover-rows), and any other drops them. {@code joint}, within a group, names
     * the cluster of linked characters the save belongs to (0 for none): when the group meets the database out of reach,
     * each cluster's members are written afterwards only with the rest of that cluster until it commits. {@code staffEdits}
     * are the staff edits made to the player not yet known stored ({@link StaffEditDone}); any store but one that keeps
     * staff edits drops them. {@code hosted} is what of a hosted bot's memory changed since last written, null for none:
     * a store that keeps it writes it in this save's transaction (docs/hosted-engine.md §10), and any other drops it:
     * a deliberate deviation (design §2, D-hosted-engine).
     */
    record ToSave(CharacterRow row, boolean release, boolean periodic, int group, java.util.List<Handover> handovers, long joint,
            java.util.List<StaffEditDone> staffEdits, HostedMemory.Saved hosted) {

        /** A save that carries no hosted bot's memory. */
        public ToSave(CharacterRow row, boolean release, boolean periodic, int group, java.util.List<Handover> handovers, long joint,
                java.util.List<StaffEditDone> staffEdits) {
            this(row, release, periodic, group, handovers, joint, staffEdits, null);
        }

        /** A save that carries no staff edit. */
        public ToSave(CharacterRow row, boolean release, boolean periodic, int group, java.util.List<Handover> handovers, long joint) {
            this(row, release, periodic, group, handovers, joint, java.util.List.of());
        }
    }

    /**
     * The world's audit log as a commit sees it (docs/item-integrity.md §14.6): a commit of saves must not reach the
     * database before the lines of the changes they cover reach the operating system. The log hands its lines to a writer
     * of its own, so a store reads {@link #handed} where the saves are asked for, on the game thread just after the flush,
     * and waits on {@link #awaitWritten} before it sends their commit.
     */
    interface AuditBarrier {
        /** A world with no audit log: nothing to wait for. */
        AuditBarrier NONE = new AuditBarrier() {
            @Override
            public long handed() {
                return 0;
            }

            @Override
            public void awaitWritten(long seq) {}
        };

        /** The number of the last flush handed to the log's writer, which only grows. */
        long handed();

        /** Returns once flush {@code seq} is with the operating system, or its write failed and was reported. */
        void awaitWritten(long seq);
    }

    /** The world's audit log, whose lines handed before saves are asked for their commit waits for; none by default. */
    default void auditBarrier(AuditBarrier barrier) {}

    /**
     * What {@link #saveAll} was asked for: each save's outcome in order, and, for each, when its commit is durable. A
     * store whose commits all wait for the log gives one list for both; one whose commit did not wait completes its save
     * first and its durability once the log holds it, or completes it exceptionally once it can no longer tell (a crash
     * of the database may have lost it).
     */
    record Asked(java.util.List<CompletableFuture<Void>> saves, java.util.List<CompletableFuture<Void>> durable) {}

    /**
     * Each save as {@link #save} or {@link #saveAndRelease} makes it, asked for at once: a store may commit several in
     * one transaction, and commits a group's together; each character's calls still run in the order made. A call that
     * throws has queued none of them.
     */
    default Asked saveAll(java.util.List<ToSave> saves) {
        java.util.List<CompletableFuture<Void>> out = new java.util.ArrayList<>(saves.size());
        for (ToSave s : saves) {
            CompletableFuture<Void> f;
            try {
                f = s.release() ? saveAndRelease(s.row()) : save(s.row());
            } catch (RuntimeException e) {
                f = CompletableFuture.failedFuture(e);
            }
            out.add(f);
        }
        return new Asked(out, out);
    }

    /** Frees the session of a claim that never joined the world, writing nothing; one this fails to free is the world's to take again. */
    @CheckResult
    default CompletableFuture<Void> release(long id) {
        return CompletableFuture.completedFuture(null);
    }

    /**
     * Upstream's recovery questions of an account ({@code player_recovery}, or a pending change of them in
     * {@code player_change_recovery}): five questions, five answers hashed as passwords, when (wall seconds) and from where
     * they were set; {@code previous} and {@code earlier}, the two passwords before the current one, kept with the
     * questions only (null in a pending change).
     */
    record Recovery(java.util.List<String> questions, java.util.List<String> answers, long dateSet, String ipSet, String previous,
            String earlier) {}

    /**
     * {@code getPlayerLoginData} (MySqlGameDatabase.java:393-414): the password as stored now; the legacy salt, "" for an
     * account made since bcrypt; and {@code banned}, until when (wall ms) the account is banned, -1 for good, 0
     * for none.
     */
    record LoginData(String password, String salt, long banned) {}

    /** The account's {@link LoginData}, or empty without an account. */
    @CheckResult
    default CompletableFuture<Optional<LoginData>> loginData(String username) {
        return unreachable("keeps security rows");
    }

    /**
     * What a login reads of an account: the character as {@link #load} returns it, its {@link LoginData}, and whether the
     * login token it was asked with opens the account here ({@code fastrsc.server.login.SessionTokens}).
     */
    record ForLogin(CharacterRow row, LoginData data, boolean token) {

        public ForLogin(CharacterRow row, LoginData data) {
            this(row, data, false);
        }
    }

    /**
     * {@link #load} and {@link #loginData} of one account at once, the login's reads before its password is checked;
     * empty when {@link #load} is.
     */
    @CheckResult
    default CompletableFuture<Optional<ForLogin>> loadForLogin(String username) {
        return loadForLogin(username, null);
    }

    /**
     * {@link #loadForLogin(String)}, and whether a live login token whose SHA-256 is {@code token} opens the account in
     * this realm, in the same read; null asks for none. A store that keeps no tokens finds none.
     */
    @CheckResult
    default CompletableFuture<Optional<ForLogin>> loadForLogin(String username, byte[] token) {
        return load(username).thenCompose(row -> row.isEmpty() ? CompletableFuture.completedFuture(Optional.<ForLogin>empty())
                : loginData(username).thenApply(d -> d.map(data -> new ForLogin(row.get(), data))));
    }

    /**
     * {@link #loadForLogin(String, byte[])} for a login whose token is a hosted bot's ({@code hosted}), which no other
     * token opens, or any other kind, which no hosted bot's token opens.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    @CheckResult
    default CompletableFuture<Optional<ForLogin>> loadForLogin(String username, byte[] token, boolean hosted) {
        return loadForLogin(username, token);
    }

    /**
     * The memory of the hosted bot of the character {@code id} as kept, with its user's on world {@code world}
     * (docs/hosted-engine.md §10): read once the character's claim holds, so it is of the save the character was read
     * at. A store that keeps none has none. A deliberate deviation (design §2, D-hosted-engine).
     */
    @CheckResult
    default CompletableFuture<HostedMemory.Loaded> hostedMemory(long id, int world) {
        return CompletableFuture.completedFuture(new HostedMemory.Loaded(0, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY,
                HostedMemory.User.NONE));
    }

    /**
     * User {@code userId}'s kept memory as its rows hold it (docs/hosted-engine.md §10.1): the hosted bot's of character
     * {@code characterId}, none for 0; their {@code bot.worldMemory} on world {@code world}, none for 0; and their {@code
     * bot.userMemory}. A store that keeps none has none.
     */
    @CheckResult
    default CompletableFuture<HostedMemory.Loaded> hostedMemoryRows(long userId, long characterId, String character, int world) {
        return CompletableFuture.completedFuture(new HostedMemory.Loaded(userId, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY,
                HostedMemory.User.NONE));
    }

    /**
     * One of user {@code userId}'s kept memory's rows replaced, where it still holds what {@code was} read of it ({@link
     * #hostedMemoryRows}): the bot's of character {@code characterId} by {@code bot}, else the world's of {@code world} by
     * {@code world}'s, else theirs by {@code user}, over {@code was}'s version alone. False, nothing written, where it
     * changed since. A store that keeps none refuses.
     */
    @CheckResult
    default CompletableFuture<Boolean> hostedMemoryReplace(long userId, long characterId, String character, int world,
            HostedMemory.Loaded was, HostedMemory.Kept kept, HostedMemory.User user) {
        return CompletableFuture.failedFuture(new UnsupportedOperationException("this store keeps no hosted memory"));
    }

    /**
     * What a login token whose SHA-256 is {@code token} opens now, {@code NONE} once revoked or lapsed: a bot link's
     * session (docs/bot-transport.md §12.2). A store that keeps no tokens finds none.
     */
    @CheckResult
    default CompletableFuture<fastrsc.server.login.SessionTokens.Kind> tokenKind(byte[] token) {
        return CompletableFuture.completedFuture(fastrsc.server.login.SessionTokens.Kind.NONE);
    }

    /**
     * Keeps {@code token} as a hosted bot's token for the character of the account named {@code username} here
     * (docs/hosted-engine.md), open for {@code unusedMs} unused and {@code idleMs} past each use: false for no such
     * account. A store that keeps no tokens keeps none. A deliberate deviation (design §2, D-hosted-engine).
     */
    @CheckResult
    default CompletableFuture<Boolean> keepHostedToken(String username, String token, long unusedMs, long idleMs) {
        return CompletableFuture.completedFuture(false);
    }

    /**
     * The secret of the map token key {@code id} ({@code map_token_keys}, docs/2026-11-24-world-map.md §7.2); null for
     * none. A store that keeps no keys finds none.
     */
    @CheckResult
    default CompletableFuture<byte[]> mapTokenKey(long id) {
        return CompletableFuture.completedFuture(null);
    }

    /** Upstream's {@code InvoluntaryChangeDetails}: the account's name now, and the change's {@code UsernameChangeType} id. */
    record FormerNameChange(String username, int changeType) {}

    /**
     * {@code queryFormerNameInvoluntaryChange} (MySqlGameDatabase.java:445-465, MySqlQueries.java:232): the account whose
     * former name {@code attempted} is, ignoring case, by its latest inappropriate (1) or released (3) change; empty for none.
     */
    @CheckResult
    default CompletableFuture<Optional<FormerNameChange>> involuntaryChange(String attempted) {
        return unreachable("keeps former names");
    }

    /** {@code getPlayerLoginDataByFormerName}'s row: the account's name now, and its {@link LoginData}. */
    record FormerNameLogin(String username, LoginData data) {}

    /**
     * {@code queryPlayerLoginDataByFormerName} (MySqlGameDatabase.java:419-443, MySqlQueries.java:141): the first account
     * whose former name is {@code formerName}, ignoring case; empty for none.
     */
    @CheckResult
    default CompletableFuture<Optional<FormerNameLogin>> loginDataByFormerName(String formerName) {
        return unreachable("keeps former names");
    }

    /**
     * A rename's rows: {@code renamePlayer}'s three updates and {@code insertFormerName}'s row (MySqlGameDatabase.java:179-221,
     * :2838-2852; MySqlQueries.java:165-167, :229). {@code formerName} is what the account and every friend entry of the
     * old name keep as its former name, {@code formerHash} what every ignore entry does; the change is kept as
     * {@code oldName}'s, made at {@code timeSec} by {@code whoChanged}.
     */
    record Rename(long characterId, String oldName, String newName, String formerName, long formerHash, int changeType, long timeSec,
            String whoChanged, String reason) {}

    /** What became of a {@link #rename}. */
    enum Renamed {
        /** Made now. */
        MADE,
        /** Parked with the world holding the session, which makes it after its player's final save. */
        PARKED,
        /** Not made: a world holds the session and the rename was to be made only while none does. */
        HELD,
        /** Not made: the world holding the session is down or its heartbeat is stale, so nothing would make it. */
        STALE,
        /** Not made: another account holds the new name. */
        TAKEN,
        /** Not made: the account no longer has the old name (made already, or there is no such account). */
        GONE
    }

    /**
     * How a {@link #rename} meets a session a world holds.
     *
     * @param park whether a world holding the session gets the rename parked, to make after its player's final save;
     *     else nothing is made while any world holds it
     * @param logoutEpoch the epoch of this world's own session whose player is logging out, which the rename is made
     *     under at once (UsernameChange.java:35-41); 0 for none
     * @param lines what the holder tells its player when the rename is parked with it
     * @param issuer the staff member the holder tells once it makes the rename; empty for none
     */
    record Renaming(boolean park, long logoutEpoch, java.util.List<String> lines, String issuer) {
        /** Upstream's rename of a player not online (Moderator.java:620-645): made only while no world holds the session. */
        public static Renaming offline() {
            return new Renaming(false, 0, java.util.List.of(), "");
        }

        /**
         * A rename of a player online elsewhere: parked with the world holding it, telling its player {@code lines}, and
         * {@code issuer} once it is made (empty for none).
         */
        public static Renaming park(java.util.List<String> lines, String issuer) {
            return new Renaming(true, 0, lines, issuer);
        }

        /** The rename of this world's player logging out, which held its session at {@code epoch} (0 once released). */
        public static Renaming atLogout(long epoch) {
            return new Renaming(true, epoch, java.util.List.of(), "");
        }
    }

    /**
     * {@code renamePlayer} then {@code insertFormerName}: the account named anew, each friend entry of the old name (its
     * case aside) and each ignore entry of its hash moved to the new name, the change among the former names, made only
     * while the account still has the old name and no other account the new one. While a world holds the account's
     * session, but this world's player logging out ({@link Renaming#atLogout}), the rename is not made then: it is parked
     * with that world, which tells its player and makes it after the player's final save, as upstream's waits for its own
     * player (Moderator.java:605-606), or, for {@link Renaming#offline}, not made at all, as upstream's does nothing while
     * the player is online (UsernameChange.java:37-41). Waits out an outage of the database; {@code outOfReach}, null for
     * none, runs once, off the game thread, when it first waits.
     */
    @CheckResult
    default CompletableFuture<Renamed> rename(Rename r, Renaming how, Runnable outOfReach) {
        return unreachable("renames an account");
    }

    /**
     * A staff edit posted to this world (docs/staff-edits.md §4) that it did not make: refused with {@code line}, or with
     * {@code line} null missed, no player here holding the session it was posted to. Written only while the edit is still
     * the one posted ({@code attempt}) and not yet answered; off the game thread, retried through an outage.
     */
    default CompletableFuture<Void> staffEditNotMade(String requestId, int attempt, String line) {
        return CompletableFuture.completedFuture(null);
    }

    /** The epoch of the session this world's claim holds of the account named by {@code usernameHash}; 0 for none. */
    default long epochOf(long usernameHash) {
        return 0;
    }

    /**
     * {@code banPlayer} (MySqlGameDatabase.java:225-251): the account banned until {@code until} ms, -1 for good, or its
     * ban lifted with 0.
     */
    @CheckResult
    default CompletableFuture<Void> ban(String username, long until) {
        return unreachable("keeps security rows");
    }

    /**
     * Upstream's {@code player_contact_details} row (core.sql:336-348): {@code dateModified} in wall seconds, {@code ip}
     * the address it was set from.
     */
    record ContactDetails(String fullName, String zipCode, String country, String email, long dateModified, String ip) {}

    /** {@code getContactDetails}: the account's contact details, or empty when none were ever set. */
    @CheckResult
    default CompletableFuture<Optional<ContactDetails>> contactDetails(String username) {
        return unreachable("keeps security rows");
    }

    /**
     * {@code newContactDetails} with {@code insert}, an insert that fails where a row stands (its primary key is the
     * account's); else {@code updateContactDetails}, which touches nothing where none does.
     */
    @CheckResult
    default CompletableFuture<Void> putContactDetails(String username, ContactDetails d, boolean insert) {
        return unreachable("keeps security rows");
    }

    /** A password change's write (PasswordChangeRequest.java:93): the account's user's new hash. */
    @CheckResult
    default CompletableFuture<Void> changePassword(String username, String hash) {
        return changePassword(username, hash, null);
    }

    /**
     * A password change's writes (PasswordChangeRequest.java:92-103): the account's user's new hash; then, with
     * {@code previous} (null for none), the password before, the recovery questions of each of the user's accounts that
     * has them taking it as their previous and their previous as their earlier, an update that touches nothing where none
     * has them. A recovery's password is written with none (RecoveryAttemptRequest.java:145-146).
     */
    @CheckResult
    default CompletableFuture<Void> changePassword(String username, String hash, String previous) {
        return unreachable("keeps security rows");
    }

    /** The account's recovery questions, or with {@code pending} its pending change of them; empty for none, or no account. */
    @CheckResult
    default CompletableFuture<Optional<Recovery>> recovery(String username, boolean pending) {
        return unreachable("keeps security rows");
    }

    /** An insert, as upstream's is: it fails when the account already has such a row (its primary key is the account's). */
    @CheckResult
    default CompletableFuture<Void> addRecovery(String username, Recovery r, boolean pending) {
        return unreachable("keeps security rows");
    }

    /** {@code cancelRecoveryChangeRequest}: the pending change gone. */
    @CheckResult
    default CompletableFuture<Void> cancelRecoveryChange(String username) {
        return unreachable("keeps security rows");
    }

    /**
     * A {@code player_security_changes} row (core.sql:374-383; SecurityChangeLog.java:17-36): {@code event} upstream's
     * {@code eventAlias}, one of the three below; {@code timeSec} wall seconds; {@code ip} the address the change came
     * from; {@code message} what happened, which holds no password, hash or answer.
     */
    record SecurityChange(String event, long timeSec, String ip, String message) {
        /** {@code ChangeEvent.PASSWORD_CHANGE} (SecurityChangeLog.java:60). */
        public static final String PASSWORD = "pass_change";
        /** {@code ChangeEvent.RECOVERY_QUESTIONS_CHANGE} (SecurityChangeLog.java:61). */
        public static final String RECOVERY = "recovery_change";
        /** {@code ChangeEvent.CONTACT_DETAILS_CHANGE} (SecurityChangeLog.java:62). */
        public static final String CONTACT = "contact_change";
    }

    /** {@code SecurityChangeLog}'s insert (SecurityChangeLog.java:46-55): one more of the account's security changes. */
    @CheckResult
    default CompletableFuture<Void> addSecurityChange(String username, SecurityChange change) {
        return unreachable("keeps security rows");
    }

    /** The account's security changes, oldest first. */
    @CheckResult
    default CompletableFuture<java.util.List<SecurityChange>> securityChanges(String username) {
        return unreachable("keeps security rows");
    }

    /**
     * What a recovery attempt reads of an account (RecoveryAttemptRequest.java:102-112): its {@link LoginData}, its
     * recovery questions (empty for none) and whether a world that is up holds its session.
     */
    record ForRecovery(LoginData data, Optional<Recovery> recovery, boolean online) {}

    /** The account's {@link ForRecovery}, or empty without an account. */
    @CheckResult
    default CompletableFuture<Optional<ForRecovery>> forRecovery(String username) {
        return unreachable("keeps security rows");
    }

    /**
     * {@code newRecoveryAttempt} (RecoveryAttemptRequest.java:135, MySqlQueries.java:149): the attempt kept, by the
     * account, the name it was asked with, wall seconds and the address. Upstream's {@code saveLastRecoveryTryId}, which
     * nothing reads, is the account's newest attempt.
     */
    @CheckResult
    default CompletableFuture<Void> addRecoveryAttempt(String username, long timeSec, String ip) {
        return unreachable("keeps security rows");
    }

    /**
     * {@code queryInsertLoginAttempt} (MySqlGameDatabase.java:2913-2927): a login's row, false when its nonce breaks the
     * table's unique key (sqlite/patches/2023_02_01_former_names.sql:22-25); a null nonce never does.
     */
    @CheckResult
    default CompletableFuture<Boolean> insertLoginAttempt(long playerId, String ip, long timeSec, int clientVersion, String nonce) {
        return unreachable("keeps login rows");
    }

    /** Upstream's {@code PlayerIps}: the players row's {@code login_ip} and {@code creation_ip}. */
    record PlayerIps(String loginIp, String creationIp) {}

    /**
     * {@code queryPlayerIps} (MySqlGameDatabase.java:2374-2392, {@code fetchPlayerIps} at MySqlQueries.java:175): the IPs of
     * the account named {@code username}, ignoring case as {@code LIKE} does on an escaped name, or empty without one.
     */
    @CheckResult
    default CompletableFuture<Optional<PlayerIps>> playerIps(String username) {
        return unreachable("keeps IPs");
    }

    /**
     * Upstream's {@code LinkedPlayer}: the account's id, name, {@code banned} (until when, -1 for good, 0 for none), group,
     * and its user's {@code global_mute} and {@code mute_expires} ({@link UserFlags}), null for none.
     */
    record LinkedPlayer(long id, String username, long banned, int groupId, Long globalMute, Long muteExpires) {}

    /**
     * Every account whose login or creation IP is one of {@code ips}, as the worlds write addresses, each matched whole;
     * the caller decides which addresses relate ({@code ClientAddresses.relatable}),
     * a deliberate deviation (design §2, D-related-addresses).
     */
    @CheckResult
    default CompletableFuture<java.util.List<LinkedPlayer>> linkedPlayers(java.util.List<String> ips) {
        return unreachable("keeps IPs");
    }

    /** An account's ban and its user's mutes, each an end: -1 for good, 0 for none, else wall ms. */
    record Sanctions(long banned, long muteExpires, long globalMute) {}

    /**
     * The sanctions stored for each account {@code usernames} names, its case aside, by the name lowered as Java lowers
     * it; a name with no account left out. A staff command's reach test reads them for a target not online on its world
     * ({@link fastrsc.server.staff.SanctionReach}), so a change made elsewhere counts before the world's staff index has it,
     * a deliberate deviation (design §2, D-sanction-reach). A store that keeps no accounts holds none.
     */
    @CheckResult
    default CompletableFuture<java.util.Map<String, Sanctions>> sanctions(java.util.Collection<String> usernames) {
        return CompletableFuture.completedFuture(java.util.Map.of());
    }

    /**
     * Every character of this realm as staff commands read it without its rows ({@link StaffIndex}), by id: its name,
     * group, ban as {@link LoginData}'s, login and creation IPs, login date, the total of its maximum levels, and its
     * user's {@code mute_expires} and {@code global_mute} ({@link UserFlags}).
     */
    @CheckResult
    default CompletableFuture<java.util.List<StaffIndex.Entry>> staffIndex() {
        return unreachable("keeps the staff index");
    }

    /** The deployment's staff rules ({@code staff_rules}); upstream's split for a store that keeps none. */
    @CheckResult
    default CompletableFuture<fastrsc.server.staff.StaffRules> staffRules() {
        return CompletableFuture.completedFuture(fastrsc.server.staff.StaffRules.DEFAULT);
    }

    /**
     * {@code queryInsertPlayerMute} for each character's account (MySqlQueries.java:133; MySqlGameDatabase.java:2686-2704,
     * :2762-2790): the user's {@code flag}, an end, set to {@code end}. {@code username} names the lane, the first
     * character's.
     */
    @CheckResult
    default CompletableFuture<Void> insertMute(String username, java.util.List<Long> characterIds, Flag flag, long end) {
        return unreachable("writes mutes alone");
    }

    /**
     * {@code updateMute} for each character's account (MySqlQueries.java:215, MySqlGameDatabase.java:2706-2722, :2792-2822):
     * the user's {@code flag} set to {@code end} where one is stored.
     */
    @CheckResult
    default CompletableFuture<Void> updateMute(String username, java.util.List<Long> characterIds, Flag flag, long end) {
        return unreachable("writes mutes alone");
    }

    /**
     * {@code lines} told to every character of the user owning the account {@code username} that a world holds, the
     * account's own aside: a mute's notice to the user's other characters online, as the mute is theirs too, a
     * deliberate deviation (design §2, D-user-state). A store whose accounts are each a user of their own tells none.
     */
    @CheckResult
    default CompletableFuture<Void> tellOtherCharacters(String username, java.util.List<String> lines) {
        return CompletableFuture.completedFuture(null);
    }

    /**
     * Each mute stored for the users of the realm's characters last logged in from the IP set to 0; from any address its
     * mute held ({@code ClientAddresses.held}), an IPv6 one's /56, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    @CheckResult
    default CompletableFuture<Void> clearMutesByLoginIp(String ip) {
        return unreachable("writes mutes alone");
    }

    /**
     * {@code players.banned} set for each account (MySqlGameDatabase.java:254-268): the account's ban replaced by one
     * until {@code until} ms, -1 for good, none at 0; each of {@code kick} unregistered wherever its session is held as
     * its ban commits.
     */
    @CheckResult
    default CompletableFuture<Void> banAll(java.util.List<String> usernames, long until, java.util.Collection<String> kick) {
        return unreachable("keeps security rows");
    }

    /**
     * {@code copyPassword} (MySqlQueries.java:82): the account named exactly {@code to} given the password and legacy salt
     * of the one named {@code from}, ignoring case.
     */
    @CheckResult
    default CompletableFuture<Void> copyPassword(String from, String to) {
        return unreachable("keeps security rows");
    }

    /** {@code updatePlayerLocation} (MySqlQueries.java:216): the character's tile, the rest of its row as stored. */
    @CheckResult
    default CompletableFuture<Void> moveCharacter(String username, long characterId, int x, int y) {
        return unreachable("moves a character alone");
    }

    /**
     * One stored item gone (save_InventoryRemove, save_BankRemove, save_ItemPurge; MySqlQueries.java:109, :112, :118): the item
     * {@code loaded} from the container (0 inventory, 1 equipment, 2 bank), while its slot still holds it as loaded; else
     * nothing, as upstream's statement keyed by the item's id deletes nothing once the item is gone.
     */
    @CheckResult
    default CompletableFuture<Void> removeItem(String username, long characterId, int container, CharacterRow.Slot loaded) {
        return unreachable("removes an item alone");
    }

    /**
     * {@code save_BankRemovePartialStack} (MySqlQueries.java:113): the amount of the stack {@code loaded} set, while its slot
     * still holds it as loaded; else nothing.
     */
    @CheckResult
    default CompletableFuture<Void> setItemAmount(String username, long characterId, int container, CharacterRow.Slot loaded, int amount) {
        return unreachable("removes an item alone");
    }

    /**
     * An account's state as every world keeps a copy of it (docs/account-changes.md §4.3): its name and former name, its
     * rank, its ban as {@link LoginData}'s, and its user's {@link UserFlags}. {@code version} rises by one with every
     * account change, so a copy takes a state only when it is later than its own.
     */
    record AccountState(long id, String username, String formerName, int rank, long version, long banned, UserFlags flags) {}

    /**
     * The user's mutes and map opt-out, which every account of the user shares (docs/account-changes.md §2.4): upstream
     * keeps the mutes in the player's cache as {@code mute_expires}, {@code global_mute} (Longs) and {@code shadow_mute} (a
     * Boolean) (Player.java:1346-1376, :2120-2136). Each end is -1 for good, 0 for none, else wall ms; null where upstream
     * would hold no key, which its offline mutes tell from 0 ({@code queryCheckPlayerMute}'s {@code Integer.MIN_VALUE},
     * PlayerModerator.java:366, and {@code ::muteall}'s skipped count, :590-614). {@code shadowMute} is null
     * likewise: a mute stores false too (PlayerModerator.java:341), which the cache's digest shows. {@code mapHidden}: hidden from the public world map ({@code ::mapoptout}).
     */
    record UserFlags(Long muteExpires, Long globalMute, Boolean shadowMute, boolean mapHidden) {
        public static final UserFlags NONE = new UserFlags(null, null, null, false);

        /** The flag's value, null for none ({@link #mapHidden} false). */
        public Object get(Flag f) {
            return switch (f) {
                case MUTE_EXPIRES -> muteExpires;
                case GLOBAL_MUTE -> globalMute;
                case SHADOW_MUTE -> shadowMute;
                case MAP_HIDDEN -> mapHidden ? Boolean.TRUE : null;
            };
        }

        /** These flags with {@code f} set to {@code v}: a Long for an end, a Boolean for the others; null for none. */
        public UserFlags with(Flag f, Object v) {
            return switch (f) {
                case MUTE_EXPIRES -> new UserFlags((Long) v, globalMute, shadowMute, mapHidden);
                case GLOBAL_MUTE -> new UserFlags(muteExpires, (Long) v, shadowMute, mapHidden);
                case SHADOW_MUTE -> new UserFlags(muteExpires, globalMute, (Boolean) v, mapHidden);
                case MAP_HIDDEN -> new UserFlags(muteExpires, globalMute, shadowMute, Boolean.TRUE.equals(v));
            };
        }
    }

    /** One of {@link UserFlags}, by the name staff rows and upstream's cache give it. */
    enum Flag {
        MUTE_EXPIRES("mute_expires"),
        GLOBAL_MUTE("global_mute"),
        SHADOW_MUTE("shadow_mute"),
        MAP_HIDDEN("map_hidden");

        /** Every flag's name, which no character's cache holds: a save leaves out a key of one. */
        public static final java.util.Set<String> NAMES = java.util.Set.of("mute_expires", "global_mute", "shadow_mute", "map_hidden");

        public final String key;

        Flag(String key) {
            this.key = key;
        }
    }

    /** How a {@link FlagChange} writes its flag. */
    enum FlagMode {
        /** The flag set to the value. */
        SET,
        /** {@code updateMute} (MySqlGameDatabase.java:2706-2722): set only where one is stored. */
        UPDATE,
        /**
         * As {@link #SET}, where the stored value is still {@link FlagChange#expected}: a change made on what a world last
         * knew stored, which a later change of the flag from elsewhere wins over.
         */
        SET_IF
    }

    /** One user flag an {@link AccountChange} writes; {@code expected} is {@link FlagMode#SET_IF}'s alone. */
    record FlagChange(Flag flag, Object value, FlagMode mode, Object expected) {
        public FlagChange(Flag flag, Object value, FlagMode mode) {
            this(flag, value, mode, null);
        }
    }

    /**
     * An account change (docs/account-changes.md §4.2): absolute values for the account named {@code username}, null
     * leaving a field as it is; with {@code kick}, the player is unregistered wherever its session is held then;
     * {@code passwordOf} names the account whose password and legacy salt the account takes, null for none. One
     * transaction writes the state, its staff row ({@code action} by {@code issuer}) and the version, and tells every
     * other world: a deliberate deviation (design §2, D-account-state). {@code command} is a staff command's, for a
     * target another world holds; null for none.
     */
    record AccountChange(String username, Integer rank, Long banned, java.util.List<FlagChange> flags, boolean kick, String issuer,
            String action, String passwordOf, Command command) {}

    /**
     * What a staff command's change of an account asks beyond its state, tested and done in the change's transaction
     * (docs/account-changes.md §4.2, §4.9).
     *
     * @param issuerGroup the staff member's group: a change of another account of that rank or above, other than a
     *     player's (group 10), is refused, upstream's test of a target online on its world (Moderator.java:1240-1245,
     *     Event.java:1037) made on the stored rank; null for none
     * @param heldOnly whether the change is made only while a world holds the account's session, as a kick: else it is
     *     refused as not online
     * @param lines what upstream's online path tells the target, which the world holding its session tells its player
     *     after taking the change
     */
    record Command(Integer issuerGroup, boolean heldOnly, java.util.List<String> lines) {}

    /** What became of an {@link AccountChange}. */
    enum Changed {
        /** Made: the state is the account's after it. */
        MADE,
        /** Refused by the command's rank test, nothing written: the state is the account's as it stands. */
        REFUSED,
        /** Not made, as no world held the session of a change made only where it is: the state as it stands. */
        NOT_HELD,
        /** No account of that name: no state. */
        NO_ACCOUNT
    }

    /**
     * An account change's outcome: the account's state as the change found it and after it ({@link Changed}; null
     * without the account), and the world that held its session and the character it held there, the account's of that
     * world's realm, 0 for none or when the change did not read it.
     */
    record ChangeOutcome(Changed changed, AccountState before, AccountState state, int heldBy, long heldCharacter) {
        /** The state after a change that was made, else empty. */
        public Optional<AccountState> made() {
            return changed == Changed.MADE ? Optional.of(state) : Optional.empty();
        }
    }

    /**
     * The account change {@code change}, durable once it completes, waiting out an outage of the database; its outcome.
     * {@code outOfReach}, null for none, runs once, off the game thread, when the change first waits for the database.
     */
    @CheckResult
    default CompletableFuture<ChangeOutcome> changeAccount(AccountChange change, Runnable outOfReach) {
        return unreachable("keeps accounts");
    }

    /** Where this world's game log rows go (upstream's log tables, mysql/core.sql); null for a store that keeps none. */
    default GameLogWriter.Sink gameLogs() {
        return null;
    }

    /** Where this world's login history goes ({@link LoginHistory}); null for a store that keeps none. */
    default LoginHistory.Sink loginHistory() {
        return null;
    }

    @Override
    void close();
}
