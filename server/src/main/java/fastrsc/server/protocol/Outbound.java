package fastrsc.server.protocol;

import java.util.List;

/**
 * The engine's outbound messages, each one of upstream's outgoing structs (net/rsc/PayloadValidator.java:14-118) as
 * data, which each family's {@link Generator} encodes. A record's comment gives the custom client's layout, which
 * {@code custom.Generator} writes; bare line numbers are PayloadCustomGenerator.java's.
 */
public sealed interface Outbound {

    /** The {@code OpcodeOut} it is, by the custom generator's opcode for it. */
    int opcode();

    /** How far {@link #cut} cuts it: the characters of its text or the entries of its list; 0 for one it cannot. */
    default int extent() {
        return 0;
    }

    /**
     * It with its text cut to its first {@code n} characters, or its list to its first {@code n} entries, for a client
     * whose read buffer does not hold it whole; null for one that cannot be cut. A deliberate deviation (design §2, U258).
     */
    default Outbound cut(int n) {
        return null;
    }

    /** {@code s} cut to its first {@code n} characters. */
    private static String first(String s, int n) {
        return s.length() > n ? s.substring(0, n) : s;
    }

    /** {@code l}'s first {@code n} entries. */
    private static <T> List<T> first(List<T> l, int n) {
        return l.size() > n ? List.copyOf(l.subList(0, n)) : l;
    }

    /** An item as a container packet shows it: the amount only for a stack or a note, else 0. */
    record Shown(int id, int amount, boolean noted, boolean wielded) {}

    /** 4 SEND_LOGOUT_REQUEST_CONFIRM, no payload. */
    record LogoutConfirm() implements Outbound {
        public int opcode() {
            return 4;
        }
    }

    /**
     * 5 SEND_QUESTS, the whole list (PayloadCustomGenerator.java:335-351): flag 0, the count, then per
     * quest its id, the player's stage and its name.
     */
    record Quests(int[] ids, int[] stages, String[] names) implements Outbound {
        public int opcode() {
            return 5;
        }
    }

    /**
     * 5 SEND_QUESTS, one quest's stage (PayloadCustomGenerator.java:347-350), and once it is complete the whole list, which
     * is what an authentic client is sent instead, and nothing before (ActionSender.java:1183-1198).
     */
    record QuestUpdate(int id, int stage, Quests list) implements Outbound {
        public int opcode() {
            return 5;
        }
    }

    /** 25 SEND_WORLD_INFO (PayloadCustomGenerator.java:806-813). */
    record WorldInfo(int serverIndex, int planeWidth, int planeHeight, int planeFloor, int distanceBetweenFloors)
            implements Outbound {
        public int opcode() {
            return 25;
        }
    }

    /**
     * 36 SEND_BUBBLE (PayloadCustomGenerator.java:377-382): a telegrab's or Iban blast's bubble, or a
     * teleport's, at an offset from the player it is sent to (ActionSender.java:1659-1664).
     */
    record TeleBubble(boolean grab, int dx, int dy) implements Outbound {
        public int opcode() {
            return 36;
        }
    }

    /**
     * 134 SEND_STATUS_PROGRESS_BAR (:697-706): 1 shows the bar with its delay and count, 2 hides it, 3
     * moves it to a count (ActionSender.java:2013-2033).
     */
    record ProgressBar(int interfaceId, int delay, int timesRepeat) implements Outbound {
        public int opcode() {
            return 134;
        }
    }

    /** 34 SEND_EXPERIENCE_TOGGLE (:310-313). */
    record ExperienceToggle(boolean frozen) implements Outbound {
        public int opcode() {
            return 34;
        }
    }

    /** 42 SEND_BANK_OPEN (PayloadCustomGenerator.java:626-637): the count, the bank size, then each id and amount. */
    record BankOpen(int maxBankSize, List<int[]> items) implements Outbound {
        public int opcode() {
            return 42;
        }
    }

    /** 51 SEND_PRIVACY_SETTINGS (:394-400); the hidden status only 38 and 69 are sent (Payload69Generator.java:171-178). */
    record PrivacySettings(int blockChat, int blockPrivate, int blockTrade, int blockDuel, int hideStatus) implements Outbound {
        public int opcode() {
            return 51;
        }
    }

    /** 53 SEND_INVENTORY (:559-572). */
    record Inventory(List<Shown> items) implements Outbound {
        public int opcode() {
            return 53;
        }
    }

    /** 84 SEND_STOPSLEEP, no payload. */
    record StopSleep() implements Outbound {
        public int opcode() {
            return 84;
        }
    }

    /**
     * 90 SEND_INVENTORY_UPDATEITEM (:579-595). An empty slot ({@code id} and {@code amount} both 0) is
     * written as three zero fields.
     */
    record InventoryUpdateItem(int slot, Shown item) implements Outbound {
        public int opcode() {
            return 90;
        }
    }

    /** 109 SEND_IGNORE_LIST (:538-548): each name and former name twice. */
    record IgnoreList(List<String> names, List<String> formerNames) implements Outbound {
        public int opcode() {
            return 109;
        }

        @Override
        public int extent() {
            return names.size();
        }

        @Override
        public Outbound cut(int n) {
            return new IgnoreList(first(names, n), first(formerNames, n));
        }
    }

    /** 111 SEND_ON_TUTORIAL (:193-196). */
    record OnTutorial(boolean onTutorial) implements Outbound {
        public int opcode() {
            return 111;
        }
    }

    /** 113 SEND_IRONMAN (:708-717): the details only for action 0. */
    record IronMan(int interfaceId, int action, int type, int restriction) implements Outbound {
        public int opcode() {
            return 113;
        }
    }

    /** 114 SEND_FATIGUE (:365-370): percent, then the authentic 750ths, of {@code MAX_FATIGUE} 150,000. */
    record Fatigue(int serverFatigue) implements Outbound {
        public int opcode() {
            return 114;
        }
    }

    /** 115 SEND_ON_BLACK_HOLE (:198-201). */
    record OnBlackHole(boolean onBlackHole) implements Outbound {
        public int opcode() {
            return 115;
        }
    }

    /** 123 SEND_INVENTORY_REMOVE_ITEM (:574-577). */
    record InventoryRemoveItem(int slot) implements Outbound {
        public int opcode() {
            return 123;
        }
    }

    /** 129 SEND_COMBAT_STYLE (:353-356). */
    record CombatStyle(int style) implements Outbound {
        public int opcode() {
            return 129;
        }
    }

    /** 131 SEND_SERVER_MESSAGE (:732-746), with no sender: icon, type, the "has sender" flag, the text. */
    record ServerMessage(int icon, int type, String message) implements Outbound {
        public int opcode() {
            return 131;
        }

        @Override
        public int extent() {
            return message.length();
        }

        @Override
        public Outbound cut(int n) {
            return new ServerMessage(icon, type, first(message, n));
        }
    }

    /**
     * 131 SEND_SERVER_MESSAGE (:732-746) with a sender: the name twice, as every recording has it
     * (ActionSender.java:1241-1263).
     */
    record ServerMessageFrom(int icon, int type, String message, String sender) implements Outbound {
        public int opcode() {
            return 131;
        }

        @Override
        public int extent() {
            return message.length();
        }

        @Override
        public Outbound cut(int n) {
            return new ServerMessageFrom(icon, type, first(message, n), sender);
        }
    }

    /**
     * 131 SEND_SERVER_MESSAGE in full (ActionSender.java:1241-1263, PayloadCustomGenerator.java:732-746): the
     * sender's name twice when there is one, then the colour string when it is neither null nor empty.
     */
    record ServerMessageColoured(int icon, int type, String message, String sender, String colour) implements Outbound {
        public int opcode() {
            return 131;
        }

        @Override
        public int extent() {
            return message.length();
        }

        @Override
        public Outbound cut(int n) {
            return new ServerMessageColoured(icon, type, first(message, n), sender, colour);
        }
    }

    /** 222 SEND_BOX for a big box, else 89 SEND_BOX2: the message (ActionSender.java:157-162, PayloadCustomGenerator.java:177-182). */
    record Box(boolean big, String message) implements Outbound {
        public int opcode() {
            return big ? 222 : 89;
        }

        @Override
        public int extent() {
            return message.length();
        }

        @Override
        public Outbound cut(int n) {
            return new Box(big, first(message, n));
        }
    }

    /** 132 SEND_AUCTION_PROGRESS, 0: the auction list cleared (OpenMarketTask.java:22-24). */
    record AuctionClear() implements Outbound {
        public int opcode() {
            return 132;
        }
    }

    /**
     * One listing as a chunk carries it (OpenMarketTask.java:70-83): the seller's name only when it is not
     * the viewer's own, the hours left as a byte.
     */
    record AuctionListing(int auctionId, int catalogId, int amountLeft, int price, boolean mine, String seller, int hoursLeft) {}

    /** 132 SEND_AUCTION_PROGRESS, 1: a chunk of listings, its count a short (OpenMarketTask.java:45-91). */
    record AuctionChunk(List<AuctionListing> listings) implements Outbound {
        public int opcode() {
            return 132;
        }
    }

    /** An offered item as the trade screens show it: catalog id, amount, noted. */
    record Offered(int id, int amount, boolean noted) {}

    /** 92 SEND_TRADE_WINDOW (:402-405): the other player's server index. */
    record TradeWindow(int serverIndex) implements Outbound {
        public int opcode() {
            return 92;
        }
    }

    /** 128 SEND_TRADE_CLOSE, no payload. */
    record TradeClose() implements Outbound {
        public int opcode() {
            return 128;
        }
    }

    /** 15 SEND_TRADE_ACCEPTED, or 162 SEND_TRADE_OTHER_ACCEPTED (:407-411): one byte. */
    record TradeAccept(boolean other, boolean accepted) implements Outbound {
        public int opcode() {
            return other ? 162 : 15;
        }
    }

    /**
     * 97 SEND_TRADE_OTHER_ITEMS (:438-459): the other player's offer, then this player's; each item's
     * id, a noted byte on a bank-notes world, the amount.
     */
    record TradeItems(List<Offered> theirs, List<Offered> mine, boolean notes) implements Outbound {
        public int opcode() {
            return 97;
        }
    }

    /**
     * 20 SEND_TRADE_OPEN_CONFIRM (:413-436): the other player's name, their offer, then this player's;
     * each side's noted byte as the sender put it in.
     */
    record TradeConfirm(String with, List<Offered> theirs, boolean theirNotes, List<Offered> mine, boolean myNotes)
            implements Outbound {
        public int opcode() {
            return 20;
        }
    }

    /** 176 SEND_DUEL_WINDOW (PayloadCustomGenerator.java:462-465): the other player's server index. */
    record DuelWindow(int serverIndex) implements Outbound {
        public int opcode() {
            return 176;
        }
    }

    /** 225 SEND_DUEL_CLOSE, no payload. */
    record DuelClose() implements Outbound {
        public int opcode() {
            return 225;
        }
    }

    /** 30 SEND_DUEL_SETTINGS (:481-487): no retreat, no magic, no prayer, no weapons, a byte each. */
    record DuelSettings(boolean[] options) implements Outbound {
        public int opcode() {
            return 30;
        }
    }

    /** 210 SEND_DUEL_ACCEPTED, or 253 SEND_DUEL_OTHER_ACCEPTED (:489-493): the flag. */
    record DuelAccept(boolean other, boolean accepted) implements Outbound {
        public int opcode() {
            return other ? 253 : 210;
        }
    }

    /** 6 SEND_DUEL_OPPONENTS_ITEMS (:467-479): the other side's stake, the noted byte on a world with notes. */
    record DuelOpponentItems(List<Offered> items, boolean notes) implements Outbound {
        public int opcode() {
            return 6;
        }
    }

    /** One member's row in a party packet, as {@code ActionSender.sendParty} fills it (ActionSender.java:2344-2359). */
    record PartyRow(String username, int rank, boolean online, int hits, int maxHits, int combatLevel, int skull, int dead,
            int shareLoot, int members, int inCombat, int shareExp, long expShared) {}

    /** 116 SEND_PARTY, 0 (PayloadCustomGenerator.java:924-946): the leader, whether this player leads, then each member. */
    record PartyInfo(String leader, boolean isLeader, List<PartyRow> rows) implements Outbound {
        public int opcode() {
            return 116;
        }

        @Override
        public int extent() {
            return rows.size();
        }

        @Override
        public Outbound cut(int n) {
            return new PartyInfo(leader, isLeader, first(rows, n));
        }
    }

    /** 116 SEND_PARTY, 1: the party left (ActionSender.java:2415-2419). */
    record PartyLeave() implements Outbound {
        public int opcode() {
            return 116;
        }
    }

    /** 116 SEND_PARTY, 2 (PayloadCustomGenerator.java:946-949): who invites, then the party's name. */
    record PartyInvitation(String inviter, String partyName) implements Outbound {
        public int opcode() {
            return 116;
        }
    }

    /** A party in the list: its size and search-join setting. */
    record PartyListed(int id, int size, int allowSearchJoin, int points) {}

    /** 116 SEND_PARTY_LIST, 4 (PayloadCustomGenerator.java:953-964): each party, numbered from 1. */
    record PartyList(List<PartyListed> parties) implements Outbound {
        public int opcode() {
            return 116;
        }

        @Override
        public int extent() {
            return parties.size();
        }

        @Override
        public Outbound cut(int n) {
            return new PartyList(first(parties, n));
        }
    }

    /** 116 SEND_PARTY_SETTINGS (PayloadCustomGenerator.java:966-973, ActionSender.java:2448-2457): 3, the three settings, two allowances. */
    record PartySettings(int kick, int invite, int searchJoin, boolean allowed0, boolean allowed1) implements Outbound {
        public int opcode() {
            return 116;
        }
    }

    /** One member's row in the clan packet, as {@code ActionSender.sendClan} fills it (ActionSender.java:2313-2318). */
    record ClanRow(String username, int rank, boolean online) {}

    /**
     * 112 SEND_CLAN, 0 (PayloadCustomGenerator.java:878-892, ActionSender.java:2299-2320): the clan's name, tag and leader,
     * whether this player leads, then each member.
     */
    record ClanInfo(String name, String tag, String leader, boolean isLeader, List<ClanRow> rows) implements Outbound {
        public int opcode() {
            return 112;
        }

        @Override
        public int extent() {
            return rows.size();
        }

        @Override
        public Outbound cut(int n) {
            return new ClanInfo(name, tag, leader, isLeader, first(rows, n));
        }
    }

    /** 112 SEND_CLAN, 1: the clan left (ActionSender.java:2409-2413). */
    record ClanLeave() implements Outbound {
        public int opcode() {
            return 112;
        }
    }

    /** 112 SEND_CLAN, 2 (PayloadCustomGenerator.java:893-896, ActionSender.java:2421-2427): who invites, then the clan's name. */
    record ClanInvitation(String inviter, String clanName) implements Outbound {
        public int opcode() {
            return 112;
        }
    }

    /** A clan in the list. */
    record ClanListed(int id, String name, String tag, int size, int allowSearchJoin, int points) {}

    /** 112 SEND_CLAN_LIST, 4 (PayloadCustomGenerator.java:899-912, ActionSender.java:2363-2385): each clan, numbered from 1. */
    record ClanList(List<ClanListed> clans) implements Outbound {
        public int opcode() {
            return 112;
        }

        @Override
        public int extent() {
            return clans.size();
        }

        @Override
        public Outbound cut(int n) {
            return new ClanList(first(clans, n));
        }
    }

    /** 112 SEND_CLAN_SETTINGS (PayloadCustomGenerator.java:914-922, ActionSender.java:2437-2446): 3, the three settings, two allowances. */
    record ClanSettings(int kick, int invite, int searchJoin, boolean allowed0, boolean allowed1) implements Outbound {
        public int opcode() {
            return 112;
        }
    }

    /** 98 SEND_EXPSHARED (PayloadCustomGenerator.java:315-318). */
    record ExpShared(int value) implements Outbound {
        public int opcode() {
            return 98;
        }
    }

    /**
     * 172 SEND_DUEL_CONFIRMWINDOW (:495-523): the other player's name, their stake, then this player's, then the
     * four options.
     */
    record DuelConfirm(String with, List<Offered> theirs, List<Offered> mine, boolean notes, boolean[] options) implements Outbound {
        public int opcode() {
            return 172;
        }
    }

    /** 147 SEND_NPC_KILLS (:769-774). */
    record NpcKills(int total, int recentNpcId, int recentKills) implements Outbound {
        public int opcode() {
            return 147;
        }
    }

    /**
     * 149 SEND_FRIEND_UPDATE (:529-536): the world name only when there is one.
     *
     * @param worldNumber the number of the world the friend is on when that is another world of the deployment, which a
     *     client before 205 is sent where upstream would send its own world's (ActionSender.java:615-618); else 0
     */
    record FriendUpdate(String name, String formerName, int onlineStatus, String worldName, int worldNumber) implements Outbound {
        public int opcode() {
            return 149;
        }
    }

    /**
     * 237 SEND_UPDATE_IGNORE_LIST_BECAUSE_NAME_CHANGE (PayloadCustomGenerator.java:550-557, Payload235Generator.java:411-418):
     * an ignored player renamed, the new name and the old twice each.
     */
    record IgnoreRenamed(String name, String formerName, boolean updateExisting) implements Outbound {
        public int opcode() {
            return 237;
        }
    }

    /**
     * {@code sendFriendList}: the whole list at login, each friend as {@link FriendUpdate} has it. A client before 205 is
     * sent it in one SEND_FRIEND_LIST, every other one update per friend (ActionSender.java:510-573). The custom
     * generator has no opcode for SEND_FRIEND_LIST; this is 203's.
     */
    record FriendList(List<FriendUpdate> friends) implements Outbound {
        public int opcode() {
            return 71;
        }

        @Override
        public int extent() {
            return friends.size();
        }

        @Override
        public Outbound cut(int n) {
            return new FriendList(first(friends, n));
        }
    }

    /**
     * 131 SEND_SERVER_MESSAGE, the trade request the other player is shown (PlayerTradeHandler.java:175-179): past 204 a
     * TRADE message (6) with the sender's name and icon and no text, which every generator but the 204-and-below ones
     * writes as {@link ServerMessageFrom}; up to 204 an INVENTORY message, "{@code <name>: wishes to trade with you}".
     */
    record TradeRequest(int icon, String sender) implements Outbound {
        public int opcode() {
            return 131;
        }
    }

    /**
     * 150 SEND_BANK_PRESET (:645-673): per slot an item, or {@code ItemId.NOTHING} (-1) as one byte; the
     * amount only when above 0.
     */
    record BankPreset(int slot, List<Shown> inventory, List<Shown> equipment) implements Outbound {
        public int opcode() {
            return 150;
        }
    }

    /** 153 SEND_EQUIPMENT_STATS (:320-333): five bytes, then the same five as ints. */
    record EquipmentStats(int armour, int aim, int power, int magic, int prayer) implements Outbound {
        public int opcode() {
            return 153;
        }
    }

    /**
     * 156 SEND_STATS (:213-294): every current level, every max level, every experience, the quest
     * points. The arrays are in the order the generator writes, which is skill id order for the
     * authentic eighteen and then runecraft and harvesting. {@code prayDrain} and {@code influence} are
     * {@code StatInfoStruct}'s {@code hasPrayDrain} and {@code computedInfluence}, which {@code sendStats} fills
     * from the world's settings (ActionSender.java:1648-1653).
     *
     * <p>Every generator but 69's writes the prayer and the magic through the struct's getters, which mix in the good
     * and evil prayers' and magics' fields; no world of the authentic table has those skills, so each is the struct's
     * default 1 (StatInfoStruct.java:35-55), and the levels show as the {@code shown} methods give them. Their
     * experience getters take the unsigned higher of the experience and 0, which is the experience
     * (StatInfoStruct.java:202-216, MathUtil.java:5-7).
     */
    record Stats(int[] current, int[] max, long[] xp, int questPoints, boolean prayDrain, int influence) implements Outbound {

        /** {@code Skill.PRAYER} and {@code Skill.MAGIC} of the authentic table. */
        public static final int PRAYER = 5;
        public static final int MAGIC = 6;

        public int opcode() {
            return 156;
        }

        /**
         * {@code getCurrentPrayer} (StatInfoStruct.java:144-148): the level, at least 1; a level of 0 or less is 0 where
         * the world has prayers.
         */
        public int shownCurrentPrayer() {
            int level = current[PRAYER];
            return !prayDrain || Math.min(level, 1) > 0 ? Math.max(level, 1) : 0;
        }

        /** {@code getCurrentMagic} (StatInfoStruct.java:158-160): the level, at least 1. */
        public int shownCurrentMagic() {
            return Math.max(current[MAGIC], 1);
        }

        /** {@code getMaxPrayer} (StatInfoStruct.java:174-176). */
        public int shownMaxPrayer() {
            return Math.max(max[PRAYER], 1);
        }

        /** {@code getMaxMagic} (StatInfoStruct.java:186-188). */
        public int shownMaxMagic() {
            return Math.max(max[MAGIC], 1);
        }

        /** The current level of {@code skill} as the getters show it. */
        public int shownCurrent(int skill) {
            return skill == PRAYER ? shownCurrentPrayer() : skill == MAGIC ? shownCurrentMagic() : current[skill];
        }

        /** The max level of {@code skill} as the getters show it. */
        public int shownMax(int skill) {
            return skill == PRAYER ? shownMaxPrayer() : skill == MAGIC ? shownMaxMagic() : max[skill];
        }
    }

    /** 33 SEND_EXPERIENCE (ActionSender.java:1366-1371, Payload235Generator.java:237-241): a stat's experience alone. */
    record Experience(int skill, long xp) implements Outbound {
        public int opcode() {
            return 33;
        }
    }

    /** 159 SEND_STAT (:296-302). */
    record Stat(int skill, int current, int max, long xp) implements Outbound {
        public int opcode() {
            return 159;
        }
    }

    /**
     * 120 SEND_PRIVATE_MESSAGE (PayloadCustomGenerator.java:748-754): the sender twice, its icon, the enciphered line.
     * A 235 client's carries the sender's world and the server's count of private messages too
     * (ActionSender.java:1296-1297, Payload235Generator.java:517-533).
     */
    record PrivateMessage(String name, String formerName, int icon, int iconAuthentic, String message, int worldNumber, int sentCount)
            implements Outbound {
        public int opcode() {
            return 120;
        }
    }

    /**
     * 120 SEND_PRIVATE_MESSAGE of a global chat line read as a private one (ActionSender.java:1291-1320): the custom client's
     * from {@code Global$} and the sender's name; an authentic client's from {@code Global$}, the sender named in colour
     * before the line, with the sender's authentic icon.
     */
    record GlobalPrivateMessage(String sender, int icon, int iconAuthentic, String message, int worldNumber, int sentCount)
            implements Outbound {
        public int opcode() {
            return 120;
        }
    }

    /** 87 SEND_PRIVATE_MESSAGE_SENT (PayloadCustomGenerator.java:756-760): the recipient and the enciphered line. */
    record PrivateMessageSent(String name, String message) implements Outbound {
        public int opcode() {
            return 87;
        }
    }

    /** 148 SEND_OPENPK_POINTS (PayloadCustomGenerator.java:776-779). */
    record OpenPkPoints(long amount) implements Outbound {
        public int opcode() {
            return 148;
        }
    }

    /** 144 SEND_OPENPK_POINTS_TO_GP_RATIO, no payload: the client's points-for-coins screen (ActionSender.java:468-471). */
    record OpenPkPointsToGpRatio() implements Outbound {
        public int opcode() {
            return 144;
        }
    }

    /**
     * SEND_YOPTIN, no payload: only 69's map has it (Payload69Generator.java:35, :90), so no custom opcode names it and
     * every other family is sent nothing.
     */
    record Yoptin() implements Outbound {
        public int opcode() {
            return -1;
        }
    }

    /** 183 SEND_CANT_LOGOUT, no payload. */
    record CantLogout() implements Outbound {
        public int opcode() {
            return 183;
        }
    }

    /** 182 SEND_WELCOME_INFO (:792-804): the recovery field is 14 less the days, within 14 days of a change. */
    record WelcomeInfo(String lastIp, int daysSinceLogin, int daysSinceRecoveryChange) implements Outbound {
        public int opcode() {
            return 182;
        }
    }

    /** 118 SEND_KILL_ANNOUNCEMENT, the kill feed (PayloadCustomGenerator.java:762-767). */
    record KillAnnouncement(String victim, String attacker, int killType) implements Outbound {
        public int opcode() {
            return 118;
        }
    }

    /**
     * 101 SEND_SHOP_OPEN (PayloadCustomGenerator.java:675-688): the size, the general flag, the sell and buy
     * modifiers and the stock sensitivity, then per item its id, amount and base amount.
     */
    record ShopOpen(boolean general, int sellModifier, int buyModifier, int stockSensitivity, int[] ids, int[] amounts,
            int[] baseAmounts) implements Outbound {
        public int opcode() {
            return 101;
        }
    }

    /** 204 SEND_PLAY_SOUND (:372-375): the sound's name. */
    record PlaySound(String name) implements Outbound {
        public int opcode() {
            return 204;
        }
    }

    /** 206 SEND_PRAYERS_ACTIVE (:358-363). */
    record PrayersActive(boolean[] active) implements Outbound {
        public int opcode() {
            return 206;
        }
    }

    /** 248, the lockstep bundle's end (reference Player.java:2579-2591), no payload. */
    record TickEnd() implements Outbound {
        public int opcode() {
            return 248;
        }
    }

    /** 249 SEND_BANK_UPDATE (:638-643): an emptied slot reads id 0 for the custom client (ActionSender.java:1999). */
    record BankUpdate(int slot, int id, int amount) implements Outbound {
        public int opcode() {
            return 249;
        }
    }

    /** 53 SEND_INVENTORY after a bank withdraw, which only the custom client is sent (Bank.java:627-629). */
    record InventoryAfterWithdraw(Inventory inventory) implements Outbound {
        public int opcode() {
            return 53;
        }
    }

    /**
     * A skill's experience changed (Skills.java:236-242): the custom client is sent the whole stat, 159 SEND_STAT; an
     * authentic client the experience, 33 SEND_EXPERIENCE.
     */
    record ExperienceChange(int skill, int current, int max, long xp) implements Outbound {
        public int opcode() {
            return 159;
        }
    }

    /** 250 SEND_UNLOCKED_APPEARANCES (:976-1006): six counts, then one bit per entry; only skin colours vary. */
    record UnlockedAppearances(boolean[] skinColours) implements Outbound {
        public int opcode() {
            return 250;
        }
    }

    /** 254 SEND_EQUIPMENT (:597-607): the count, then per worn item its slot, id and a stack's amount. */
    record Equipment(int count, List<int[]> worn) implements Outbound {
        public int opcode() {
            return 254;
        }
    }

    /** 255 SEND_EQUIPMENT_UPDATE (:609-619): an empty slot is id 0xFFFF and no amount. */
    record EquipmentUpdate(int slot, int id, int amount) implements Outbound {
        public int opcode() {
            return 255;
        }
    }

    /**
     * 240 SEND_GAME_SETTINGS (ActionSender.java:640-687, PayloadCustomGenerator.java:204-209): the three game settings,
     * then the custom client's options as {@code custom} holds them, which a 235 client is not sent
     * (Payload235Generator.java:284-289). The PK mode and the changes of it left only 38 and 69 are sent
     * (Payload69Generator.java:163-169).
     */
    record GameSettings(int camera, int mouse, int sound, byte[] custom, int pkMode, int pkChanges) implements Outbound {
        public int opcode() {
            return 240;
        }
    }

    /**
     * 245 SEND_OPTIONS_MENU_OPEN (ActionSender.java:1203-1222, PayloadCustomGenerator.java:184-191): the count and each
     * option; a 235 client is sent the first five (Payload235Generator.java:145-152).
     */
    record Menu(List<String> options) implements Outbound {
        public int opcode() {
            return 245;
        }

        @Override
        public int extent() {
            return options.size();
        }

        @Override
        public Outbound cut(int n) {
            return new Menu(first(options, n));
        }
    }

    /** 244 SEND_SLEEP_FATIGUE (ActionSender.java:495-502): the fatigue as the custom client's bytes, or a 235 client's 750ths. */
    record SleepFatigue(int serverFatigue, byte[] custom) implements Outbound {
        public int opcode() {
            return 244;
        }
    }

    /**
     * 52 SEND_SYSTEM_UPDATE (ActionSender.java:1976-1980), resent every ten ticks of the shutdown event
     * (Server.java:986-996): the whole seconds left, which the custom client is sent in fiftieths over 32
     * (PayloadCustomGenerator.java:203-206), and the ticks left, which a client of 196 to 235 is sent (catalogue P7),
     * a deliberate deviation (design §2, U46).
     */
    record SystemUpdate(int seconds, int ticksLeft) implements Outbound {
        public int opcode() {
            return 52;
        }
    }

    /** A packet whose payload every family's generator writes as it is: no payload, or the sleep screen's image. */
    record Built(int opcode, byte[] payload) implements Outbound {}
}
