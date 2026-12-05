package fastrsc.server.protocol;

import java.util.List;

/**
 * A client packet as the engine takes it: one of upstream's incoming structs (net/rsc/struct/incoming/*.java) as a
 * record with the struct's field names and defaults, and the {@link Op} it was parsed as. Every protocol's decoder
 * makes these; handlers read nothing else.
 */
public sealed interface Inbound {

    Op op();

    /** {@code OpcodeIn} (net/rsc/enums/OpcodeIn.java), in its order. */
    enum Op {
        HEARTBEAT,
        WALK_TO_ENTITY,
        WALK_TO_POINT,
        CONFIRM_LOGOUT,
        LOGOUT,
        BLINK,
        COMBAT_STYLE_CHANGED,
        QUESTION_DIALOG_ANSWER,
        PLAYER_APPEARANCE_CHANGE,
        SOCIAL_ADD_IGNORE,
        SOCIAL_ADD_DELAYED_IGNORE,
        SOCIAL_ADD_FRIEND,
        SOCIAL_SEND_PRIVATE_MESSAGE,
        SOCIAL_REMOVE_FRIEND,
        SOCIAL_REMOVE_IGNORE,
        DUEL_FIRST_SETTINGS_CHANGED,
        DUEL_FIRST_ACCEPTED,
        DUEL_DECLINED,
        DUEL_OFFER_ITEM,
        DUEL_SECOND_ACCEPTED,
        INTERACT_WITH_BOUNDARY,
        INTERACT_WITH_BOUNDARY2,
        CAST_ON_BOUNDARY,
        USE_WITH_BOUNDARY,
        NPC_TALK_TO,
        NPC_COMMAND,
        NPC_COMMAND2,
        NPC_ATTACK,
        CAST_ON_NPC,
        NPC_USE_ITEM,
        PLAYER_CAST_PVP,
        PLAYER_USE_ITEM,
        PLAYER_ATTACK,
        PLAYER_DUEL,
        PLAYER_INIT_TRADE_REQUEST,
        PLAYER_FOLLOW,
        CAST_ON_GROUND_ITEM,
        GROUND_ITEM_USE_ITEM,
        GROUND_ITEM_TAKE,
        CAST_ON_INVENTORY_ITEM,
        ITEM_USE_ITEM,
        ITEM_UNEQUIP_FROM_INVENTORY,
        ITEM_EQUIP_FROM_INVENTORY,
        ITEM_UNEQUIP_FROM_EQUIPMENT,
        ITEM_EQUIP_FROM_BANK,
        ITEM_REMOVE_TO_BANK,
        ITEM_COMMAND,
        ITEM_DROP,
        CAST_ON_SELF,
        CAST_ON_LAND,
        OBJECT_COMMAND,
        OBJECT_COMMAND2,
        CAST_ON_SCENERY,
        USE_ITEM_ON_SCENERY,
        SHOP_CLOSE,
        SHOP_BUY,
        SHOP_SELL,
        PLAYER_ACCEPTED_INIT_TRADE_REQUEST,
        PLAYER_DECLINED_TRADE,
        PLAYER_ADDED_ITEMS_TO_TRADE_OFFER,
        PLAYER_ACCEPTED_TRADE,
        PRAYER_ACTIVATED,
        PRAYER_DEACTIVATED,
        GAME_SETTINGS_CHANGED,
        CHAT_MESSAGE,
        COMMAND,
        PRIVACY_SETTINGS_CHANGED,
        REPORT_ABUSE,
        BANK_CLOSE,
        BANK_WITHDRAW,
        BANK_DEPOSIT,
        BANK_DEPOSIT_ALL_FROM_INVENTORY,
        BANK_DEPOSIT_ALL_FROM_EQUIPMENT,
        BANK_SAVE_PRESET,
        BANK_LOAD_PRESET,
        INTERFACE_OPTIONS,
        SLEEPWORD_ENTERED,
        SKIP_TUTORIAL,
        ON_BLACK_HOLE,
        NPC_DEFINITION_REQUEST,
        LOGIN,
        RELOGIN,
        REGISTER_ACCOUNT,
        FORGOT_PASSWORD,
        RECOVERY_ATTEMPT,
        CHANGE_RECOVERY_REQUEST,
        CHANGE_DETAILS_REQUEST,
        CHANGE_PASS,
        SET_RECOVERY,
        SET_DETAILS,
        CANCEL_RECOVERY_REQUEST,
        SEND_DEBUG_INFO,
        KNOWN_PLAYERS;

        /**
         * Whether the op leaves an open menu open: the answer, heartbeat, known players, chat, private messages,
         * combat style, game and privacy settings (PayloadProcessorManager.java:174-188). Every other op cancels it.
         */
        public boolean keepsMenu() {
            return switch (this) {
                case QUESTION_DIALOG_ANSWER, HEARTBEAT, KNOWN_PLAYERS, CHAT_MESSAGE, SOCIAL_SEND_PRIVATE_MESSAGE,
                        COMBAT_STYLE_CHANGED, GAME_SETTINGS_CHANGED, PRIVACY_SETTINGS_CHANGED -> true;
                default -> false;
            };
        }
    }

    /** {@code Point}, as a struct holds a coordinate. */
    record Point(int x, int y) {}

    /** {@code BankStruct}. */
    record Bank(Op op, int catalogID, int amount, boolean noted, int magicNumber, int presetSlot) implements Inbound {}

    /** {@code ChatStruct}: the line deciphered ({@code DataConversions.getEncryptedString}). */
    record Chat(Op op, String message) implements Inbound {}

    /** {@code CombatStyleStruct}. */
    record CombatStyle(Op op, int style) implements Inbound {}

    /** {@code CommandStruct}. */
    record Command(Op op, String command) implements Inbound {}

    /** {@code DebugInfoStruct}. */
    record DebugInfo(Op op, String infoString) implements Inbound {}

    /** {@code EquipStruct}. */
    record Equip(Op op, int slotIndex) implements Inbound {}

    /** {@code FriendStruct}: the name, and for a private message its line deciphered, else null. */
    record Friend(Op op, String player, String message) implements Inbound {}

    /** {@code GameSettingStruct}. */
    record GameSetting(Op op, int index, int value, int cameraModeAuto, int playerKiller, int mouseButtonOne, int soundDisabled)
            implements Inbound {}

    /** {@code ItemCommandStruct}: {@code amount} 1 unless the packet carries one. */
    record ItemCommand(Op op, int index, int amount, int realIndex, int commandIndex) implements Inbound {}

    /** {@code ItemOnGroundItemStruct}. */
    record ItemOnGroundItem(Op op, Point groundItemCoord, int slotIndex, int groundItemId) implements Inbound {}

    /** {@code ItemOnItemStruct}. */
    record ItemOnItem(Op op, int slotIndex1, int slotIndex2) implements Inbound {}

    /** {@code ItemOnMobStruct}. */
    record ItemOnMob(Op op, int serverIndex, int slotIndex) implements Inbound {}

    /** {@code ItemOnObjectStruct}: {@code direction} 0 unless the packet carries one. */
    record ItemOnObject(Op op, Point coordObject, int direction, int slotID, int itemID) implements Inbound {}

    /** {@code KnownPlayersStruct}. */
    record KnownPlayers(Op op, int playerCount, int[] playerServerIndex, int[] playerServerAppearanceId) implements Inbound {}

    /** {@code MenuOptionStruct}. */
    record MenuOption(Op op, int option) implements Inbound {}

    /** {@code NoPayloadStruct}. */
    record NoPayload(Op op) implements Inbound {}

    /** {@code OptionsStruct}: {@code value}, {@code value2} and {@code value3} are bytes. */
    record Options(Op op, int index, int value, int value2, int value3, int slot, int to, String pin, int id, int amount, int price,
            String name, String tag, String player) implements Inbound {}

    /**
     * {@code PlayerAppearanceStruct}: {@code chosenClass} is the {@code Classes} ordinal, -1 for none, and
     * {@code ironmanMode} and {@code isOneXp} -1 unless the packet carries them.
     */
    record PlayerAppearance(Op op, int headRestrictions, int headType, int bodyType, int mustEqual2, int hairColour, int topColour,
            int trouserColour, int skinColour, int chosenClass, int pkMode, int ironmanMode, int isOneXp) implements Inbound {}

    /** {@code PlayerDuelStruct}: the arrays null unless the packet is an offer. */
    record PlayerDuel(Op op, int targetPlayerID, int duelCount, int[] duelCatalogIDs, int[] duelAmounts, boolean[] duelNoted,
            int disallowRetreat, int disallowMagic, int disallowPrayer, int disallowWeapons) implements Inbound {}

    /** {@code PlayerTradeStruct}: the arrays null unless the packet is an offer. */
    record PlayerTrade(Op op, int targetPlayerID, int tradeCount, int[] tradeCatalogIDs, int[] tradeAmounts, boolean[] tradeNoted,
            int tradeAccepted) implements Inbound {}

    /** {@code PrayerStruct}. */
    record Prayer(Op op, int prayerID) implements Inbound {}

    /** {@code PrivacySettingsStruct}. */
    record PrivacySettings(Op op, int hideStatus, int blockChat, int blockPrivate, int blockTrade, int blockDuel) implements Inbound {}

    /** {@code ReportStruct}: {@code reason} and {@code suggestsOrMutes} are bytes. */
    record Report(Op op, String targetPlayerName, int reason, int suggestsOrMutes) implements Inbound {}

    /** {@code SecuritySettingsStruct}: each array null unless the op carries it and it was read whole. */
    record SecuritySettings(Op op, String[] passwords, String[] questions, String[] answers, String[] details) implements Inbound {}

    /** {@code ShopStruct}. */
    record Shop(Op op, int catalogID, int stockAmount, int price, int amount) implements Inbound {}

    /** {@code SleepStruct}. */
    record Sleep(Op op, int sleepDelay, String sleepWord) implements Inbound {}

    /**
     * {@code SpellStruct}, with the spell's id as sent: {@code Constants.spellToEnum} gives null for an unknown id
     * (constants/Constants.java:283-297) and {@code SpellHandler} acts on that null (SpellHandler.java:192), so the
     * handler looks it up.
     */
    record Spell(Op op, int spell, int targetIndex, Point targetCoord, int direction) implements Inbound {

        /**
         * Where a retro book's spell is numbered from, past any id a short carries: 38 and 69 name a spell by its book and
         * its index there (Payload69Parser.java:389-430), a {@code Spells} constant no {@code spellMap} id gives, carried
         * as this plus its place in {@link #RETRO_SPELLS}.
         */
        public static final int RETRO = 1 << 16;

        /** The good book's five, then the evil book's (Payload69Parser.java:392-429). */
        public static final List<String> RETRO_SPELLS = List.of("CHILL_BOLT", "BURST_OF_STRENGTH", "CAMOFLAUGE", "ROCK_SKIN",
                "WIND_BOLT_R", "CONFUSE_R", "THICK_SKIN", "SHOCK_BOLT", "ELEMENTAL_BOLT", "FEAR");
    }

    /** {@code TargetMobStruct}. */
    record TargetMob(Op op, int serverIndex) implements Inbound {}

    /** {@code TargetObjectStruct}: {@code direction} 0 unless the packet carries one. */
    record TargetObject(Op op, Point coordObject, int direction) implements Inbound {}

    /** {@code TargetPositionStruct}. */
    record TargetPosition(Op op, Point coordinate, int itemId) implements Inbound {}

    /** {@code WalkStruct}: the first step, then each step's offsets. */
    record Walk(Op op, Point firstStep, List<Point> steps) implements Inbound {}
}
