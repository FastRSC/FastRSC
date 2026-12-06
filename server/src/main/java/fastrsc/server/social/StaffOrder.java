package fastrsc.server.social;

/**
 * What a change made on one world, or by an account tool, does on the other worlds of a deployment, as data: to a player
 * online there, what upstream's one world does to its own player there and then; to their staff indexes, what
 * upstream's one database shows every staff lookup at once. A world applies an order at its next tick boundary, through
 * its {@link Receiver}.
 */
public sealed interface StaffOrder {



    /**
     * A character registered or made at its first login on another world, of the realm named: the row a staff lookup by
     * name finds in upstream's players table from then on (MySqlGameDatabase.java:605-660), for this world's staff index,
     * which holds every identity of the deployment (docs/account-changes.md §4.8).
     */
    record CharacterMade(long id, String username, int groupId, String loginIp, String creationIp, long loginDate, int totalLevel,
            String realm) implements StaffOrder {}


    /**
     * An IP ban or IP mute made, lifted or made for good on another world, by a staff command or by its packet filter over
     * a limit ({@code RSCPacketFilter.ipBanHost}, {@code ipMuteHost}, RSCPacketFilter.java:198-323, :372, :413), which
     * upstream's one world has in force at once: a deliberate deviation (design §2, D-ip-sanctions-shared), every world of
     * the deployment takes it.
     *
     * @param until -1 for good, 0 lifted, else its end in wall ms, which every world reads alike,
     *     so a second delivery changes nothing
     * @param list what the change did to the deployment's list of hosts sanctioned for good, which every world keeps a
     *     copy of for {@code reloadIpBans}
     * @param version the kind's version the store gave the change, which orders it among the kind's changes by commit
     *     ({@code IpSanctions}); 0 for a change that has none yet, or an older jar's
     * @param world the world that made the change, 0 for none known
     */
    record IpSanctioned(boolean mute, String host, long until, Listed list, long version, int world) implements StaffOrder {}

    /** What a change did to the list kept for good, upstream's file (RSCPacketFilter.java:212, :228). */
    enum Listed {
        ADDED,
        REMOVED,
        UNTOUCHED
    }

    /**
     * {@code clearAllIpBans} or {@code clearAllIpMutes} on another world (RSCPacketFilter.java:716-743): every IP ban, or
     * mute, forgotten in memory, the list kept for good left as it is. {@code version} as {@link IpSanctioned}'s.
     */
    record IpSanctionsCleared(boolean mute, long version) implements StaffOrder {}

    /**
     * {@code reloadIpBans} or {@code reloadIpMutes} on another world (RSCPacketFilter.java:142-154). {@code version} as
     * {@link IpSanctioned}'s.
     */
    record IpSanctionsReloaded(boolean mute, long version) implements StaffOrder {}

    /**
     * A chat filter list changed by a word command's sync on another world, or by the admin module
     * ({@code syncBadwordsToDisk} and the rest, MessageFilter.java:406-431), which upstream's one world reads at its next
     * reload: a deliberate deviation (design §2, D-filter-words-shared), every world of the deployment takes it.
     *
     * @param removed the words taken off, each once for each time it was
     * @param added the words put on, in the list's order
     * @param version the kind's version the store gave the change, which orders it among the kind's changes by commit
     * @param world the world that made the change, 0 for the admin module and a data root's file
     */
    record FilterWordsChanged(fastrsc.server.player.WordFilter.Kind kind, java.util.List<String> removed, java.util.List<String> added,
            long version, int world) implements StaffOrder {}

    /**
     * An account change committed (docs/account-changes.md §4.3): the account's state after it, which every world takes
     * into its indexes and the world holding the player into its play when it is later than what it holds;
     * {@code previousName} the name it had before when the change renamed it, else null. {@code heldWorld} and
     * {@code heldEpoch} are the session the change read, 0 when it read none: that world alone, and only while its
     * player holds that epoch, unregisters it with {@code kick} and tells it {@code lines}, and with
     * {@code unregisterLater}, a {@code ::kick}'s, unregisters it again a second later should it still be there, as
     * upstream's "Manual Unregister Player" event does (Moderator.java:1057-1068). With {@code logOut}, a logout its own
     * user asked for elsewhere (a session of theirs ended or revoked), the kick is no kick: an ordinary logout request,
     * then the connection closed, so the player leaves no sooner than its client's own logout or going away would let it.
     * {@code world} made the change, 0 for the account tools. A name online in two realms holds a session in each: the
     * held one is the realm's of the world that made the change where the name plays there, else the first realm's;
     * {@code alsoKicked} are its others, each of which, with {@code kick}, its world unregisters too, told nothing.
     */
    record AccountChanged(fastrsc.server.persist.CharacterStore.AccountState state, String previousName, int heldWorld, long heldEpoch,
            boolean kick, java.util.List<String> lines, int world, boolean unregisterLater, boolean logOut,
            java.util.List<Held> alsoKicked) implements StaffOrder {

        /** A change whose kick, if any, is a kick. */
        public AccountChanged(fastrsc.server.persist.CharacterStore.AccountState state, String previousName, int heldWorld, long heldEpoch,
                boolean kick, java.util.List<String> lines, int world, boolean unregisterLater) {
            this(state, previousName, heldWorld, heldEpoch, kick, lines, world, unregisterLater, false, java.util.List.of());
        }

        public AccountChanged(fastrsc.server.persist.CharacterStore.AccountState state, String previousName, int heldWorld, long heldEpoch,
                boolean kick, java.util.List<String> lines, int world, boolean unregisterLater, boolean logOut) {
            this(state, previousName, heldWorld, heldEpoch, kick, lines, world, unregisterLater, logOut, java.util.List.of());
        }

        /** The change as the world holding {@code s}, one of {@link #alsoKicked}, takes it: kicked, told nothing. */
        public AccountChanged kickedAt(Held s) {
            return new AccountChanged(state, previousName, s.world(), s.epoch(), true, java.util.List.of(), world, false, logOut,
                    java.util.List.of());
        }
    }

    /** A session a change read: the world holding it and the epoch it holds. */
    record Held(int world, long epoch) {}

    /**
     * A rename of an account whose session another world held (docs/account-changes.md §4.9): that world, while its
     * player holds {@code heldEpoch}, tells it {@code lines} and renames it after its final save, as upstream's world
     * renames its own player (Moderator.java:605-617, PlayerService.java:102-105), then tells {@code issuer}, the staff
     * member who asked for it, that it is made; an empty issuer, the account tools', is told nothing.
     */
    record RenameParked(fastrsc.server.persist.CharacterStore.Rename rename, int heldWorld, long heldEpoch, java.util.List<String> lines,
            String issuer) implements StaffOrder {}

    /**
     * {@code lines} for the player named {@code username}, on whichever world holds it: what upstream's world tells a
     * staff member once a change it asked for is made later (UsernameChange.java:79-81), on a world that may not be the
     * staff member's.
     */
    record Told(String username, java.util.List<String> lines) implements StaffOrder {}

    /**
     * A staff member's edit of a character from the website (docs/staff-edits.md §4), for world {@code world} alone: while
     * its player of the character holds the session at {@code epoch}, the world makes {@code edit} at its next tick
     * boundary, unless the issuer's group no longer holds the edit's capability under this world's rules or the player
     * is of a staff group at or above it; the edit is made once whatever the deliveries, and marked made in the save that
     * stores it.
     *
     * @param requestId the edit's id, the page's
     * @param attempt the post's number, which the world's answer names
     * @param issuerGroup the issuer's group as the website read it with the edit
     * @param own whether the character is of the issuer's own user, whose rank never protects it from the issuer
     */
    record CharacterEdit(String requestId, int attempt, int world, long epoch, long characterId, String username, String issuerName,
            int issuerGroup, boolean own, fastrsc.server.staff.StaffEdit edit) implements StaffOrder {}

    /**
     * A staff member's delete of a listing of the realm's auction house from the website (docs/staff-pages.md), for world
     * {@code world} alone, which makes it at its next tick boundary as its in-game "[Staff] Delete Item" makes one
     * ({@code Market.staffDelete}), as {@code issuerName} of {@code issuerGroup}; refused when the listing's version is no
     * longer {@code version}. Made once whatever the deliveries: the removal's transaction marks the request made.
     */
    record AuctionDelete(String requestId, int world, String issuerName, int issuerGroup, int auction, int version) implements StaffOrder {}

    /** A world's side: what applies an order to its own players and staff index. */
    interface Receiver {
        /** Applies {@code o}; nothing when the player or character it names is not this world's. */
        void apply(StaffOrder o);
    }
}
