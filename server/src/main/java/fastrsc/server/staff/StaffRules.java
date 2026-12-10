package fastrsc.server.staff;

import java.util.EnumMap;
import java.util.Locale;
import java.util.Map;

/**
 * What each staff group may see and do outside the game's own rank checks: a capability's least group, read along
 * upstream's staff chain, Owner above Admin above Super Moderator above Moderator above Player Moderator
 * ({@code isAdmin}, {@code isSuperMod}, {@code isMod} and {@code isPlayerMod}, Player.java:1990-2008). The chain is
 * not the groups' numbers: Developer (5), Event (7), Tester (9) and User (10) are on no step of it and hold no
 * capability, as none of those four tests is true for them.
 *
 * <p>The defaults are upstream's split; a deployment moves a capability's least group with a {@code staff_rules} row
 * (V7__staff_reads.sql), which the admin module and every world read alike, so the website and the game agree.
 */
public final class StaffRules {

    public static final int OWNER = 0;
    public static final int ADMIN = 1;
    public static final int SUPER_MOD = 2;
    public static final int MOD = 3;
    public static final int DEV = 5;
    public static final int EVENT = 7;
    public static final int PLAYER_MOD = 8;
    public static final int TESTER = 9;
    public static final int USER = 10;

    /** The staff chain, senior first: the groups a least group may name. */
    private static final int[] CHAIN = {OWNER, ADMIN, SUPER_MOD, MOD, PLAYER_MOD};

    /** A capability, with its default least group. */
    public enum Capability {
        /** Names and former names looked up. */
        SEARCH(PLAYER_MOD),
        /** An account's rank, ban and mute ends, creation, former names, imports and characters. */
        ACCOUNT(PLAYER_MOD),
        /** An account's staff rows: its sanctions and account changes. */
        HISTORY(PLAYER_MOD),
        /** The abuse reports and their evidence. */
        REPORTS(PLAYER_MOD),
        /** The worlds' state. */
        WORLDS(PLAYER_MOD),
        /** The public lines of the game log: chat, global chat and the live feed. */
        LOGS_CHAT(PLAYER_MOD),
        /** The staff member's own staff rows. */
        AUDIT_OWN(PLAYER_MOD),
        /** A stored character: inventory, bank, equipment, skills, quests, tile. */
        CHARACTER(MOD),
        /**
         * The chat filter's word lists, read and changed, as the word commands change them, which are Moderator's
         * (Moderator.java:50, :126-141).
         */
        MANAGE_FILTER(MOD),
        /** The game log's trades, generic lines and drops. */
        LOGS_PLAY(MOD),
        /** An account's login history. */
        SESSIONS(MOD),
        /**
         * Every address (creation, last login, trades', sessions', staff rows', a staff command's answer) and every
         * private message: one threshold, the game's and the website's.
         */
        SEE_PRIVATE(ADMIN),
        /** Every staff member's staff rows. */
        AUDIT_ALL(ADMIN),
        /**
         * Users (docs/2026-11-27-users-and-accounts.md): found by their provider logins and accounts, their logins
         * linked and unlinked, their game password set, their online limit; the website's alone.
         */
        USERS(ADMIN),
        /**
         * The website as a user below the staff member signs in to it, in a tab of its own (View as): the website's
         * alone, as no game command does it.
         */
        VIEW_AS(ADMIN),
        /**
         * A user's rank changed on the website, as {@code ::setgroup} changes a player's, which is Admin's
         * (Event.java:1004-1007).
         */
        MANAGE_RANKS(ADMIN),
        /** A user banned or unbanned on the website, as {@code ::ban} bans a player, which is Moderator's (Moderator.java:49-51). */
        BAN(MOD),
        /**
         * A user muted or unmuted on the website, as {@code ::mute} and {@code ::gmute} mute a player, which are Player
         * Moderator's (PlayerModerator.java:39-41).
         */
        MUTE(PLAYER_MOD),
        /**
         * A user's characters online kicked on the website, as {@code ::kick} kicks a player, which is Moderator's
         * (Moderator.java:49-51, :76).
         */
        KICK(MOD),
        /**
         * The users related to one by address banned or unbanned on the website, as {@code ::banall} and {@code ::unbanall}
         * ban the players related to one, which are Super Moderator's (SuperModerator.java:36-38, :62-65).
         */
        BAN_RELATED(SUPER_MOD),
        /**
         * The IP bans and IP mutes read and changed on the website, as {@code ::viewipbans}, {@code ::ipban},
         * {@code ::viewipmutes} and {@code ::ipmute} read and change them, which are Super Moderator's
         * (SuperModerator.java:36-38, :60-75).
         */
        IP_SANCTIONS(SUPER_MOD),
        /**
         * A character's items removed, an amount lowered, moved between its inventory and bank, put on, taken off, or dropped, on
         * the website, as {@code ::ritem}, {@code ::rbitem} and {@code ::wipeinventory} remove them, which are Admin's
         * (Admins.java:86-88).
         */
        EDIT_ITEMS(ADMIN),
        /**
         * An item put on a character on the website past its quest requirements, which the game's own wield refuses: a
         * capability of its own beside {@code edit_items}, as Admin's by default.
         */
        FORCE_EQUIP(ADMIN),
        /**
         * Items made in a character's inventory or bank on the website, as {@code ::item} and {@code ::bankitem} make them
         * (Admins.java:86-88): a capability of its own, so a deployment can raise it above removing items.
         */
        SPAWN_ITEMS(ADMIN),
        /**
         * A character's levels set on the website, as {@code ::setstat} and {@code ::setcurstat} set another player's, which
         * is Admin's (Admins.java:86-88, Event.java:1166-1169).
         */
        EDIT_STATS(ADMIN),
        /** A character moved on the website, as {@code ::teleport} moves another player (Event.java:124-126). */
        EDIT_LOCATION(MOD),
        /** A character's fatigue set on the website, as {@code ::fatigue} sets it, which is Moderator's (Moderator.java:49-51). */
        EDIT_FATIGUE(MOD),
        /** A character's quest stages set on the website, as {@code ::setquest} sets them, which is Super Moderator's (SuperModerator.java:37-39). */
        EDIT_QUESTS(SUPER_MOD),
        /**
         * A character's cache keys set or removed on the website, as {@code ::setcache} and {@code ::deletecache} do, which
         * are Super Moderator's (SuperModerator.java:37-39).
         */
        EDIT_CACHE(SUPER_MOD),
        /**
         * A listing of the auction house deleted on the website, as the in-game "[Staff] Delete Item" deletes one, which is
         * a moderator's ({@code isMod}, ModeratorDeleteAuctionTask.java:28).
         */
        AUCTION(MOD);

        private final int defaultMin;

        Capability(int defaultMin) {
            this.defaultMin = defaultMin;
        }

        /** Its {@code staff_rules.capability}: the name in lower case. */
        public String key() {
            return name().toLowerCase(Locale.ROOT);
        }

        /** The capability a {@code staff_rules} row names. */
        public static Capability ofKey(String key) {
            for (Capability c : values()) {
                if (c.key().equals(key)) {
                    return c;
                }
            }
            throw new IllegalArgumentException("no staff capability is named " + key);
        }
    }

    /** Upstream's split. */
    public static final StaffRules DEFAULT = new StaffRules(new EnumMap<>(Capability.class));

    private final EnumMap<Capability, Integer> min;

    private StaffRules(EnumMap<Capability, Integer> overrides) {
        this.min = new EnumMap<>(Capability.class);
        for (Capability c : Capability.values()) {
            int g = overrides.getOrDefault(c, c.defaultMin);
            if (step(g) < 0) {
                throw new IllegalArgumentException(c.key() + "'s least group is " + g + ", which is not on the staff chain (0, 1, 2, 3, 8)");
            }
            min.put(c, g);
        }
    }

    /** The defaults with {@code minGroups}' least groups in their place; a group off the staff chain is refused. */
    public static StaffRules with(Map<Capability, Integer> minGroups) {
        return new StaffRules(minGroups.isEmpty() ? new EnumMap<>(Capability.class) : new EnumMap<>(minGroups));
    }

    /** Whether {@code group} holds {@code c}: on the staff chain, at or above its least group. */
    public boolean allows(int group, Capability c) {
        int s = step(group);
        return s >= 0 && s <= step(min.get(c));
    }

    /** {@code c}'s least group. */
    public int minGroup(Capability c) {
        return min.get(c);
    }

    /** The capabilities {@code group} holds; none off the staff chain. */
    public java.util.Set<Capability> held(int group) {
        java.util.EnumSet<Capability> out = java.util.EnumSet.noneOf(Capability.class);
        for (Capability c : Capability.values()) {
            if (allows(group, c)) {
                out.add(c);
            }
        }
        return java.util.Collections.unmodifiableSet(out);
    }

    /** Whether {@code group} holds any capability: a staff member's. */
    public boolean staff(int group) {
        for (Capability c : Capability.values()) {
            if (allows(group, c)) {
                return true;
            }
        }
        return false;
    }

    private static int step(int group) {
        for (int i = 0; i < CHAIN.length; i++) {
            if (CHAIN[i] == group) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof StaffRules r && r.min.equals(min);
    }

    @Override
    public int hashCode() {
        return min.hashCode();
    }

    @Override
    public String toString() {
        return "StaffRules" + min;
    }
}
