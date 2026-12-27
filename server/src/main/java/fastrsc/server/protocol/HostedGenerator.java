package fastrsc.server.protocol;

import fastrsc.server.player.Xp;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * A hosted bot's seat's encoding of the engine's messages (docs/hosted-engine.md §3): each {@link Outbound} the custom
 * client would be sent becomes one typed record to the bot's engine, a kind and its fields, framed in the outbox's custom
 * framing (a u16 counting itself and the kind, the kind, the fields). The same events drive it as drive the custom
 * client's {@link fastrsc.server.protocol.custom.Generator}, and each record carries what the custom client reads of its
 * packet, no more: an amount the client takes as 1 is written 1, a line enciphered for it is written as it deciphers it,
 * a field it is not sent is 0 or empty. A record it does not map is not sent to a hosted bot.
 * A deliberate deviation (design §2, D-hosted-engine).
 *
 * <p>Fields are big-endian; a string is a u16 length and its UTF-8 bytes; an offer is a u8 count, then each item's id
 * (u16), amount (u32) and noted flag (u8).
 */
public final class HostedGenerator implements Generator {

    /** Interests, a bit each, as the engine derives them from its bot's script (bot_lang's interest.rs). */
    public static final int PLAYERS = 1;
    public static final int NPCS = 1 << 1;
    public static final int GROUND = 1 << 2;
    public static final int CHAT = 1 << 3;
    public static final int FX = 1 << 4;
    public static final int SOCIAL = 1 << 5;
    public static final int REQUESTS = 1 << 6;
    public static final int FEEDS = 1 << 7;
    public static final int ALL = 0xFF;

    private static final HostedGenerator[] OF = new HostedGenerator[ALL + 1];

    static {
        for (int i = 0; i <= ALL; i++) {
            OF[i] = new HostedGenerator(i);
        }
    }

    /** The seat's of a bot that cares about everything. */
    public static final HostedGenerator INSTANCE = of(ALL);

    /** The seat's of a bot that cares about {@code interests}: the records of the rest are not written ({@link #interestOf}). */
    public static HostedGenerator of(int interests) {
        return OF[interests & ALL];
    }

    /** The player's server index and its plane's layout. */
    public static final int WORLD_INFO = 1;
    /**
     * A message: the crown (u32), the type (u8), what follows the text (u8: 1 a sender, 2 a colour), the text, the
     * sender and the colour ("" for none). A trade request is one of type 6 with the requester as its sender.
     */
    public static final int MESSAGE = 2;
    /** The whole pack: a u8 count, then each item's id (u16), amount (u32: 1 for one that neither stacks nor is noted) and flags (u8: 1 wielded, 2 noted). */
    public static final int INVENTORY = 3;
    /** A pack slot's item: its slot (u8), then the item as {@link #INVENTORY} has it; an emptied slot reads id 0. */
    public static final int INVENTORY_ITEM = 4;
    /** A pack slot emptied, the items after it moving up: its slot (u8). */
    public static final int INVENTORY_REMOVE = 5;
    /** Every skill: a u8 count, then each one's current and max level (u8 each) and experience (u32); the quest points (u8). */
    public static final int STATS = 6;
    /** One skill: its index (u8), current and max level (u8 each), experience (u32). */
    public static final int STAT = 7;
    /** One skill's experience alone: its index (u8), experience (u32). */
    public static final int EXPERIENCE = 8;
    /** The fatigue: in percent (u16), then in 750ths (u16). */
    public static final int FATIGUE = 9;
    /** The logout accepted. */
    public static final int LOGOUT = 10;
    /** The logout refused. */
    public static final int CANT_LOGOUT = 11;
    /**
     * The NPCs the world hides from the player, of those the world's feed carries, whenever they change: a u16 count, then
     * each one's index (u16), ascending, with the top bit for one the view does not add but keeps where it holds it
     * ({@code ViewUpdater.npcHidden}). Written by the seat's world ({@link fastrsc.server.net.EngineWorld}), not mapped
     * from an {@link Outbound}.
     */
    public static final int HIDDEN_NPCS = 12;
    /** Every quest: a u8 count, then each one's id (i32), stage (i32, negative done) and name. */
    public static final int QUESTS = 13;
    /** One quest's stage: its id (i32), its stage (i32). */
    public static final int QUEST = 14;
    /** The worn items: a u8 count, then each one's wield position (u8), id (u16) and amount (u32). */
    public static final int EQUIPMENT = 15;
    /** One wield position: the position (u8), the id (u16, 0xFFFF for none) and the amount (u32, 0 for none). */
    public static final int EQUIPMENT_SLOT = 16;
    /** The equipment's armour, aim, power, magic and prayer bonuses (i32 each). */
    public static final int EQUIPMENT_STATS = 17;
    /** The prayers on: a u8 count, then a u8 each, 1 for on. */
    public static final int PRAYERS = 18;
    /** The combat style (u8). */
    public static final int COMBAT_STYLE = 19;
    /** Experience frozen (u8). */
    public static final int XP_FROZEN = 20;
    /** The camera, mouse and sound settings (u8 each), then a u8 count of the custom client's options and their bytes. */
    public static final int GAME_SETTINGS = 21;
    /** The privacy settings: chat, private, trade, duel (u8 each). */
    public static final int PRIVACY = 22;
    /** An option menu: a u8 count, then each option. */
    public static final int MENU = 23;
    /** The option menu closed. */
    public static final int MENU_CLOSE = 24;
    /** A message box: big (u8), its text. */
    public static final int BOX = 25;
    /** The bank opened: its size (u16), a u16 count, then each item's id (u16) and amount (u32). */
    public static final int BANK_OPEN = 26;
    /** A bank slot (u8): its id (u16) and amount (u32); an amount of 0 takes the slot out, the rest moving up. */
    public static final int BANK_SLOT = 27;
    /** The bank closed. */
    public static final int BANK_CLOSE = 28;
    /**
     * A bank preset: its number (u16); a u8 count of pack slots, each a u8 1 and an item (id u16, noted u8, amount u32)
     * or a u8 0 for none; a u8 count of wield positions, each a u8 1 and an item (id u16, amount u32) or a u8 0.
     */
    public static final int BANK_PRESET = 29;
    /**
     * A shop opened: general (u8), the sell and buy modifiers and the stock sensitivity (u8 each), a u8 count, then each
     * item's id, stock and usual stock (u16 each).
     */
    public static final int SHOP_OPEN = 30;
    /** The shop closed. */
    public static final int SHOP_CLOSE = 31;
    /** The sleep screen: the word's image, the rest of the record (none on a screen sent again). */
    public static final int SLEEP = 32;
    /** The sleep screen's fatigue: in percent (u16), then in 750ths (u16). */
    public static final int SLEEP_FATIGUE = 33;
    /** A wrong sleep word. */
    public static final int SLEEP_WRONG = 34;
    /** Awake. */
    public static final int SLEEP_END = 35;
    /** The player died. */
    public static final int DEATH = 36;
    /** A system update: the custom client's count down (u16), the seconds left × 50 / 32. */
    public static final int SYSTEM_UPDATE = 37;
    /** The batch progress bar: its action (u8: 1 shown, 2 hidden, 3 moved), the delay (u16) and the count (u8), 0 where the action has none. */
    public static final int PROGRESS = 38;
    /** On Tutorial Island (u8). */
    public static final int TUTORIAL = 39;
    /** In the black hole (u8). */
    public static final int BLACK_HOLE = 40;
    /** The iron man interface: interface, action, mode and restriction (u8 each), the last two 0 for an action but 0. */
    public static final int IRON_MAN = 41;
    /** The appearance screen opened. */
    public static final int APPEARANCE_SCREEN = 42;
    /** The skin colours unlocked: a u8 count, then a u8 each, 1 for unlocked. */
    public static final int UNLOCKED_APPEARANCES = 43;
    /** The kill counts: all NPCs, the last NPC's id and its kills (i32 each). */
    public static final int NPC_KILLS = 44;
    /** A trade window opened with the player of a server index (u16). */
    public static final int TRADE_OPEN = 45;
    /** The trade's offers: theirs, then this player's. */
    public static final int TRADE_OFFERS = 46;
    /** A side's accept: the other's (u8), accepted (u8). */
    public static final int TRADE_ACCEPTED = 47;
    /** The trade's confirm screen: the other's name, their offer, this player's. */
    public static final int TRADE_CONFIRM = 48;
    /** The trade closed. */
    public static final int TRADE_CLOSE = 49;
    /** A duel window opened with the player of a server index (u16). */
    public static final int DUEL_OPEN = 50;
    /** The other side's stake. */
    public static final int DUEL_OFFER = 51;
    /** The duel's rules: no retreat, no magic, no prayer, no weapons (u8 each). */
    public static final int DUEL_RULES = 52;
    /** A side's accept: the other's (u8), accepted (u8). */
    public static final int DUEL_ACCEPTED = 53;
    /** The duel's confirm screen: the other's name, their stake, this player's, then the four rules (u8 each). */
    public static final int DUEL_CONFIRM = 54;
    /** The duel closed. */
    public static final int DUEL_CLOSE = 55;
    /** A private message: the sender, its former name, its crown (u32) and the line as the client deciphers it. */
    public static final int PRIVATE_MESSAGE = 56;
    /** This player's private message as sent: the recipient and the line as the client deciphers it. */
    public static final int PRIVATE_MESSAGE_SENT = 57;
    /** A friend: the name, the former name, the status (u8) and the world ("" for none). */
    public static final int FRIEND = 58;
    /** The ignore list: a u8 count, then each name and former name. */
    public static final int IGNORES = 59;
    /** An ignored name added or renamed: the name, the former name, renamed (u8). */
    public static final int IGNORE_RENAMED = 60;
    /** A teleport's or a telegrab's bubble: a telegrab's (u8), the offset from the player (i8, i8). */
    public static final int BUBBLE = 61;
    /** The kill feed: the victim, the attacker, the kind (i32). */
    public static final int KILL_FEED = 62;
    /**
     * The party: its leader, whether this player leads (u8), a u8 count, then each member's name, then its rank,
     * online, hits, max hits, combat level, skull, damaged, share loot, members, in combat and share experience (u8
     * each), and experience shared (u64).
     */
    public static final int PARTY = 63;
    /** The party left. */
    public static final int PARTY_LEAVE = 64;
    /** A party invitation: who invites, the party's name. */
    public static final int PARTY_INVITE = 65;
    /** The party's settings: kick, invite, search join, then two allowances (u8 each). */
    public static final int PARTY_SETTINGS = 66;
    /** The parties found: a u16 count, then each one's id (u16), size, search join (u8 each) and points (i32). */
    public static final int PARTY_LIST = 67;
    /** The clan: its name, tag and leader, whether this player leads (u8), a u8 count, then each member's name, rank and online (u8 each). */
    public static final int CLAN = 68;
    /** The clan left. */
    public static final int CLAN_LEAVE = 69;
    /** A clan invitation: who invites, the clan's name. */
    public static final int CLAN_INVITE = 70;
    /** The clan's settings: kick, invite, search join, then two allowances (u8 each). */
    public static final int CLAN_SETTINGS = 71;
    /** The clans found: a u16 count, then each one's id (u16), name, tag, size, search join (u8 each) and points (i32). */
    public static final int CLAN_LIST = 72;
    /** The party's experience shared (u16). */
    public static final int EXP_SHARED = 73;
    /** The PK points (u64). */
    public static final int PK_POINTS = 74;
    /** The points-for-coins screen opened. */
    public static final int PK_POINTS_SCREEN = 75;
    /** The auction list cleared. */
    public static final int AUCTION_CLEAR = 76;
    /**
     * Auction listings: a u16 count, then each one's id, item, amount left and price (i32 each), mine (u8), the seller
     * ("" for one's own) and the hours left (u8).
     */
    public static final int AUCTION = 77;
    /** The bank PIN keypad opened (1) or closed (0) (u8). */
    public static final int BANK_PIN_SCREEN = 78;
    /**
     * The Fishing Trawler's interface: the interface (u8), the action (u8: 0 shown, 1 its state, 2 hidden), then the water
     * and the fish (u16 each), the minutes left and the net broken (u8 each), all 0 but for the state.
     */
    public static final int TRAWLER = 79;
    /** The players online: their number (u16), then a u16 count of each one's name, crown (i32) and place (str). */
    public static final int ONLINE_LIST = 80;
    /**
     * What the player's view holds as the tick ends, for a seat whose views its engine checks
     * ({@link fastrsc.server.net.EngineFrames#CHECK_VIEWS}): records of {@code u8 list} and a u16 count of its entries, a
     * list over as many records as it takes, every list each tick, in order: 0 the players' indices (u16) and 1 the NPCs',
     * in the view's order; 2 the ground items' x, y and id (u16 each); 3 the scenery's and 4 the boundaries' x, y, id
     * (u16) and direction (u8); 5 the players and 6 the NPCs whose chat the view's updates carried since the last.
     * Written by the seat's world, not mapped from an {@link Outbound}.
     */
    public static final int VIEW_CHECK = 81;
    /**
     * Part of a store of the seat's bot's memory as the world keeps it (docs/hosted-engine.md §10), for its bot to start
     * from once its login is answered or its seat reattached: {@code u8 store} ({@link fastrsc.server.net.EngineFrames#STORE_BOT}
     * and on), {@code u8 part} (base or log), {@code u8 last} (the part's last chunk), its bytes; the END store last.
     * Written by the seat's world, not mapped from an {@link Outbound}.
     */
    public static final int MEMORY = 82;
    /**
     * The world saved the seat's character, its kept memory with it: {@code u8} kind, 1 periodic, 2 durable, 3 final.
     * Written by the seat's world, not mapped from an {@link Outbound}.
     */
    public static final int SAVE = 83;

    /**
     * The {@link Outbound.Built} packets' opcodes: a plugin's teleport bubble, its fields those of {@link #BUBBLE}; the
     * Fishing Trawler's interface, the bank PIN keypad and the online list, the custom client's alone; the sleep screen
     * with its image; and those with no payload.
     */
    private static final int BUILT_BUBBLE = 36;
    private static final int BUILT_APPEARANCE = 59;
    private static final int BUILT_TRAWLER = 133;
    private static final int BUILT_BANK_PIN = 135;
    private static final int BUILT_ONLINE_LIST = 136;
    private static final int BUILT_DEATH = 83;
    private static final int BUILT_SLEEP = 117;
    private static final int BUILT_SHOP_CLOSE = 137;
    private static final int BUILT_SLEEP_WRONG = 194;
    private static final int BUILT_BANK_CLOSE = 203;
    private static final int BUILT_RECOVERY_SCREEN = 224;
    private static final int BUILT_DETAILS_SCREEN = 232;
    private static final int BUILT_MENU_CLOSE = 252;

    /** A trade request's message type, {@code MessageType.TRADE}. */
    private static final int TRADE_MESSAGE = 6;

    private final int interests;

    private HostedGenerator(int interests) {
        this.interests = interests;
    }

    /** What its seat's bot cares about. */
    public int interests() {
        return interests;
    }

    /** Its kind for {@code p}, or -1 for a record a hosted bot is not sent, or one of an interest its bot has not. */
    @Override
    public int opcode(Outbound p) {
        int interest = interestOf(p);
        return interest == 0 || (interests & interest) != 0 ? kind(p) : -1;
    }

    /**
     * The interest of the records of {@code p}; 0 for one every seat is written. Each is a record the engine keeps nothing
     * of but for a script that reads it: a private or global chat line, another player's trade or duel window, a bubble,
     * the kill feed, a party's or a clan's state. A trade request is a line the bot hears, its walker's as any other's,
     * and the friends and ignores decide which players' chat it is shown: every seat is written them.
     */
    public static int interestOf(Outbound p) {
        return switch (p) {
            case Outbound.PrivateMessage _, Outbound.GlobalPrivateMessage _, Outbound.PrivateMessageSent _ -> CHAT;
            case Outbound.TradeWindow _, Outbound.TradeItems _, Outbound.TradeAccept _, Outbound.TradeConfirm _,
                    Outbound.TradeClose _, Outbound.DuelWindow _, Outbound.DuelOpponentItems _, Outbound.DuelSettings _,
                    Outbound.DuelAccept _, Outbound.DuelConfirm _, Outbound.DuelClose _ -> REQUESTS;
            case Outbound.TeleBubble _ -> FX;
            case Outbound.Built b when b.opcode() == BUILT_BUBBLE -> FX;
            case Outbound.KillAnnouncement _ -> FEEDS;
            case Outbound.PartyInfo _, Outbound.PartyLeave _, Outbound.PartyInvitation _, Outbound.PartySettings _,
                    Outbound.PartyList _, Outbound.ClanInfo _, Outbound.ClanLeave _, Outbound.ClanInvitation _,
                    Outbound.ClanSettings _, Outbound.ClanList _ -> SOCIAL;
            default -> 0;
        };
    }

    /**
     * Its kind for {@code p}, or -1 for a record a hosted bot is not sent. Every {@link Outbound} record is named here, so
     * a new one does not compile until it is mapped or listed as not sent; a {@link Outbound.Built} of an opcode not
     * named is a programming bug.
     */
    private static int kind(Outbound p) {
        return switch (p) {
            case Outbound.WorldInfo _ -> WORLD_INFO;
            case Outbound.ServerMessage _, Outbound.ServerMessageFrom _, Outbound.ServerMessageColoured _,
                    Outbound.TradeRequest _ -> MESSAGE;
            case Outbound.Inventory _, Outbound.InventoryAfterWithdraw _ -> INVENTORY;
            case Outbound.InventoryUpdateItem _ -> INVENTORY_ITEM;
            case Outbound.InventoryRemoveItem _ -> INVENTORY_REMOVE;
            case Outbound.Stats _ -> STATS;
            case Outbound.Stat _, Outbound.ExperienceChange _ -> STAT;
            case Outbound.Experience _ -> EXPERIENCE;
            case Outbound.Fatigue _ -> FATIGUE;
            case Outbound.LogoutConfirm _ -> LOGOUT;
            case Outbound.CantLogout _ -> CANT_LOGOUT;
            case Outbound.Quests _ -> QUESTS;
            case Outbound.QuestUpdate _ -> QUEST;
            case Outbound.Equipment _ -> EQUIPMENT;
            case Outbound.EquipmentUpdate _ -> EQUIPMENT_SLOT;
            case Outbound.EquipmentStats _ -> EQUIPMENT_STATS;
            case Outbound.PrayersActive _ -> PRAYERS;
            case Outbound.CombatStyle _ -> COMBAT_STYLE;
            case Outbound.ExperienceToggle _ -> XP_FROZEN;
            case Outbound.GameSettings _ -> GAME_SETTINGS;
            case Outbound.PrivacySettings _ -> PRIVACY;
            case Outbound.Menu _ -> MENU;
            case Outbound.Box _ -> BOX;
            case Outbound.BankOpen _ -> BANK_OPEN;
            case Outbound.BankUpdate _ -> BANK_SLOT;
            case Outbound.BankPreset _ -> BANK_PRESET;
            case Outbound.ShopOpen _ -> SHOP_OPEN;
            case Outbound.SleepFatigue _ -> SLEEP_FATIGUE;
            case Outbound.StopSleep _ -> SLEEP_END;
            case Outbound.SystemUpdate _ -> SYSTEM_UPDATE;
            case Outbound.ProgressBar _ -> PROGRESS;
            case Outbound.OnTutorial _ -> TUTORIAL;
            case Outbound.OnBlackHole _ -> BLACK_HOLE;
            case Outbound.IronMan _ -> IRON_MAN;
            case Outbound.UnlockedAppearances _ -> UNLOCKED_APPEARANCES;
            case Outbound.NpcKills _ -> NPC_KILLS;
            case Outbound.TradeWindow _ -> TRADE_OPEN;
            case Outbound.TradeItems _ -> TRADE_OFFERS;
            case Outbound.TradeAccept _ -> TRADE_ACCEPTED;
            case Outbound.TradeConfirm _ -> TRADE_CONFIRM;
            case Outbound.TradeClose _ -> TRADE_CLOSE;
            case Outbound.DuelWindow _ -> DUEL_OPEN;
            case Outbound.DuelOpponentItems _ -> DUEL_OFFER;
            case Outbound.DuelSettings _ -> DUEL_RULES;
            case Outbound.DuelAccept _ -> DUEL_ACCEPTED;
            case Outbound.DuelConfirm _ -> DUEL_CONFIRM;
            case Outbound.DuelClose _ -> DUEL_CLOSE;
            case Outbound.PrivateMessage _, Outbound.GlobalPrivateMessage _ -> PRIVATE_MESSAGE;
            case Outbound.PrivateMessageSent _ -> PRIVATE_MESSAGE_SENT;
            case Outbound.FriendUpdate _ -> FRIEND;
            // One FRIEND a friend, as the custom client is sent the list.
            case Outbound.FriendList _ -> EACH;
            case Outbound.IgnoreList _ -> IGNORES;
            case Outbound.IgnoreRenamed _ -> IGNORE_RENAMED;
            case Outbound.TeleBubble _ -> BUBBLE;
            case Outbound.KillAnnouncement _ -> KILL_FEED;
            case Outbound.PartyInfo _ -> PARTY;
            case Outbound.PartyLeave _ -> PARTY_LEAVE;
            case Outbound.PartyInvitation _ -> PARTY_INVITE;
            case Outbound.PartySettings _ -> PARTY_SETTINGS;
            case Outbound.PartyList _ -> PARTY_LIST;
            case Outbound.ClanInfo _ -> CLAN;
            case Outbound.ClanLeave _ -> CLAN_LEAVE;
            case Outbound.ClanInvitation _ -> CLAN_INVITE;
            case Outbound.ClanSettings _ -> CLAN_SETTINGS;
            case Outbound.ClanList _ -> CLAN_LIST;
            case Outbound.ExpShared _ -> EXP_SHARED;
            case Outbound.OpenPkPoints _ -> PK_POINTS;
            case Outbound.OpenPkPointsToGpRatio _ -> PK_POINTS_SCREEN;
            case Outbound.AuctionClear _ -> AUCTION_CLEAR;
            case Outbound.AuctionChunk _ -> AUCTION;
            case Outbound.Built b -> switch (b.opcode()) {
                case BUILT_BUBBLE -> BUBBLE;
                case BUILT_APPEARANCE -> APPEARANCE_SCREEN;
                case BUILT_TRAWLER -> TRAWLER;
                case BUILT_BANK_PIN -> BANK_PIN_SCREEN;
                case BUILT_ONLINE_LIST -> ONLINE_LIST;
                case BUILT_DEATH -> DEATH;
                case BUILT_SLEEP -> SLEEP;
                case BUILT_SHOP_CLOSE -> SHOP_CLOSE;
                case BUILT_SLEEP_WRONG -> SLEEP_WRONG;
                case BUILT_BANK_CLOSE -> BANK_CLOSE;
                case BUILT_MENU_CLOSE -> MENU_CLOSE;
                // The account's recovery and details screens: a bot sends none of their answers.
                case BUILT_RECOVERY_SCREEN, BUILT_DETAILS_SCREEN -> -1;
                default -> throw new IllegalStateException("a built packet " + b.opcode() + " no hosted record maps");
            };
            // Not sent to a hosted bot: the custom client is sent no Yoptin; the welcome screen shows the account's last
            // address and days, nothing of the game; a sound is heard, not shown; the lockstep bundle's end is the TICK
            // frame's own.
            case Outbound.Yoptin _, Outbound.WelcomeInfo _, Outbound.PlaySound _, Outbound.TickEnd _ -> -1;
        };
    }

    @Override
    public boolean write(Outbound p, Outbox o) {
        switch (p) {
            case Outbound.WorldInfo w -> o.writeShort(w.serverIndex()).writeShort(w.planeWidth()).writeShort(w.planeHeight())
                    .writeShort(w.planeFloor()).writeShort(w.distanceBetweenFloors());
            case Outbound.ServerMessage m -> message(o, m.icon(), m.type(), m.message(), null, null);
            case Outbound.ServerMessageFrom m -> message(o, m.icon(), m.type(), m.message(), m.sender(), null);
            case Outbound.ServerMessageColoured m -> message(o, m.icon(), m.type(), m.message(), m.sender(), m.colour());
            case Outbound.TradeRequest t -> message(o, t.icon(), TRADE_MESSAGE, "", t.sender(), null);
            case Outbound.Inventory inv -> inventory(o, inv);
            case Outbound.InventoryAfterWithdraw w -> inventory(o, w.inventory());
            case Outbound.InventoryUpdateItem u -> {
                o.writeByte(u.slot());
                Outbound.Shown s = u.item();
                // An emptied slot is sent as zeros, which the custom client reads as an unworn item 0.
                item(o, s.id() == 0 && s.amount() == 0 ? new Outbound.Shown(0, 0, false, false) : s);
            }
            case Outbound.InventoryRemoveItem r -> o.writeByte(r.slot());
            case Outbound.Stats s -> {
                o.writeByte(s.current().length);
                for (int i = 0; i < s.current().length; i++) {
                    o.writeByte(s.shownCurrent(i)).writeByte(s.shownMax(i)).writeInt(Xp.customWire(s.xp()[i]));
                }
                o.writeByte(s.questPoints());
            }
            case Outbound.Stat s -> o.writeByte(s.skill()).writeByte(s.current()).writeByte(s.max()).writeInt(Xp.customWire(s.xp()));
            case Outbound.ExperienceChange s ->
                o.writeByte(s.skill()).writeByte(s.current()).writeByte(s.max()).writeInt(Xp.customWire(s.xp()));
            case Outbound.Experience e -> o.writeByte(e.skill()).writeInt(Xp.customWire(e.xp()));
            case Outbound.Fatigue f -> o.writeShort(f.serverFatigue() / 1500).writeShort(f.serverFatigue() / 200);
            case Outbound.LogoutConfirm _, Outbound.CantLogout _, Outbound.StopSleep _, Outbound.TradeClose _,
                    Outbound.DuelClose _, Outbound.PartyLeave _, Outbound.ClanLeave _, Outbound.OpenPkPointsToGpRatio _,
                    Outbound.AuctionClear _ -> {}
            case Outbound.Quests q -> {
                o.writeByte(q.ids().length);
                for (int i = 0; i < q.ids().length; i++) {
                    o.writeInt(q.ids()[i]).writeInt(q.stages()[i]);
                    string(o, q.names()[i]);
                }
            }
            case Outbound.QuestUpdate q -> o.writeInt(q.id()).writeInt(q.stage());
            case Outbound.Equipment e -> {
                o.writeByte(e.worn().size());
                for (int[] w : e.worn()) {
                    o.writeByte(w[0]).writeShort(w[1]).writeInt(Math.max(w[2], 1));
                }
            }
            case Outbound.EquipmentUpdate u -> o.writeByte(u.slot()).writeShort(u.id()).writeInt(u.id() == 0xFFFF ? 0 : Math.max(u.amount(), 1));
            case Outbound.EquipmentStats s -> o.writeInt(s.armour()).writeInt(s.aim()).writeInt(s.power()).writeInt(s.magic())
                    .writeInt(s.prayer());
            case Outbound.PrayersActive a -> flags(o, a.active());
            case Outbound.CombatStyle c -> o.writeByte(c.style());
            case Outbound.ExperienceToggle t -> o.writeByte(t.frozen() ? 1 : 0);
            case Outbound.GameSettings g -> o.writeByte(g.camera()).writeByte(g.mouse()).writeByte(g.sound()).writeByte(g.custom().length)
                    .write(g.custom());
            case Outbound.PrivacySettings s -> o.writeByte(s.blockChat()).writeByte(s.blockPrivate()).writeByte(s.blockTrade())
                    .writeByte(s.blockDuel());
            case Outbound.Menu m -> {
                o.writeByte(m.options().size());
                for (String s : m.options()) {
                    string(o, s);
                }
            }
            case Outbound.Box b -> {
                o.writeByte(b.big() ? 1 : 0);
                string(o, b.message());
            }
            case Outbound.BankOpen b -> {
                o.writeShort(b.maxBankSize()).writeShort(b.items().size());
                for (int[] i : b.items()) {
                    o.writeShort(i[0]).writeInt(i[1]);
                }
            }
            // The custom client is sent the slot as a byte, and an emptied one's id as 0 (ActionSender.java:1999).
            case Outbound.BankUpdate u -> o.writeByte(u.slot()).writeShort(u.amount() == 0 ? 0 : u.id()).writeInt(u.amount());
            case Outbound.BankPreset b -> {
                o.writeShort(b.slot());
                o.writeByte(b.inventory().size());
                for (Outbound.Shown s : b.inventory()) {
                    if (s == null) {
                        o.writeByte(0);
                    } else {
                        o.writeByte(1).writeShort(s.id()).writeByte(s.noted() ? 1 : 0).writeInt(Math.max(s.amount(), 1));
                    }
                }
                o.writeByte(b.equipment().size());
                for (Outbound.Shown s : b.equipment()) {
                    if (s == null) {
                        o.writeByte(0);
                    } else {
                        o.writeByte(1).writeShort(s.id()).writeInt(Math.max(s.amount(), 1));
                    }
                }
            }
            case Outbound.ShopOpen s -> {
                o.writeByte(s.general() ? 1 : 0).writeByte(s.sellModifier()).writeByte(s.buyModifier()).writeByte(s.stockSensitivity())
                        .writeByte(s.ids().length);
                for (int i = 0; i < s.ids().length; i++) {
                    o.writeShort(s.ids()[i]).writeShort(s.amounts()[i]).writeShort(s.baseAmounts()[i]);
                }
            }
            case Outbound.SleepFatigue f -> o.write(f.custom());
            case Outbound.SystemUpdate u -> o.writeShort((int) (((double) u.seconds() / 32D) * 50));
            case Outbound.ProgressBar b -> {
                int action = b.interfaceId();
                o.writeByte(action).writeShort(action == 1 ? b.delay() : 0).writeByte(action > 0 && action != 2 ? b.timesRepeat() : 0);
            }
            case Outbound.OnTutorial t -> o.writeByte(t.onTutorial() ? 1 : 0);
            case Outbound.OnBlackHole b -> o.writeByte(b.onBlackHole() ? 1 : 0);
            case Outbound.IronMan i -> o.writeByte(i.interfaceId()).writeByte(i.action()).writeByte(i.action() == 0 ? i.type() : 0)
                    .writeByte(i.action() == 0 ? i.restriction() : 0);
            case Outbound.UnlockedAppearances a -> flags(o, a.skinColours());
            case Outbound.NpcKills k -> o.writeInt(k.total()).writeInt(k.recentNpcId()).writeInt(k.recentKills());
            case Outbound.TradeWindow w -> o.writeShort(w.serverIndex());
            case Outbound.TradeItems t -> {
                offer(o, t.theirs(), t.notes());
                offer(o, t.mine(), t.notes());
            }
            case Outbound.TradeAccept a -> o.writeByte(a.other() ? 1 : 0).writeByte(a.accepted() ? 1 : 0);
            case Outbound.TradeConfirm c -> {
                string(o, c.with());
                offer(o, c.theirs(), c.theirNotes());
                offer(o, c.mine(), c.myNotes());
            }
            case Outbound.DuelWindow w -> o.writeShort(w.serverIndex());
            case Outbound.DuelOpponentItems d -> offer(o, d.items(), d.notes());
            case Outbound.DuelSettings s -> {
                for (boolean b : s.options()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.DuelAccept a -> o.writeByte(a.other() ? 1 : 0).writeByte(a.accepted() ? 1 : 0);
            case Outbound.DuelConfirm c -> {
                string(o, c.with());
                offer(o, c.theirs(), c.notes());
                offer(o, c.mine(), c.notes());
                for (boolean b : c.options()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.PrivateMessage m -> {
                string(o, m.name());
                string(o, m.formerName());
                o.writeInt(m.icon());
                string(o, line(m.message()));
            }
            case Outbound.GlobalPrivateMessage m -> {
                String from = "Global$" + m.sender();
                string(o, from);
                string(o, from);
                o.writeInt(m.icon());
                string(o, line(m.message()));
            }
            case Outbound.PrivateMessageSent m -> {
                string(o, m.name());
                string(o, line(m.message()));
            }
            case Outbound.FriendUpdate f -> {
                string(o, f.name());
                string(o, f.formerName());
                o.writeByte(f.onlineStatus());
                string(o, f.worldName());
            }
            case Outbound.IgnoreList l -> {
                o.writeByte(l.names().size());
                for (int i = 0; i < l.names().size(); i++) {
                    string(o, l.names().get(i));
                    string(o, l.formerNames().get(i));
                }
            }
            case Outbound.IgnoreRenamed r -> {
                string(o, r.name());
                string(o, r.formerName());
                o.writeByte(r.updateExisting() ? 1 : 0);
            }
            case Outbound.TeleBubble b -> o.writeByte(b.grab() ? 1 : 0).writeByte(b.dx()).writeByte(b.dy());
            case Outbound.KillAnnouncement k -> {
                string(o, k.victim());
                string(o, k.attacker());
                o.writeInt(k.killType());
            }
            case Outbound.PartyInfo i -> {
                string(o, i.leader());
                o.writeByte(i.isLeader() ? 1 : 0).writeByte(i.rows().size());
                for (Outbound.PartyRow r : i.rows()) {
                    string(o, r.username());
                    o.writeByte(r.rank()).writeByte(r.online() ? 1 : 0).writeByte(r.hits()).writeByte(r.maxHits())
                            .writeByte(r.combatLevel()).writeByte(r.skull()).writeByte(r.dead()).writeByte(r.shareLoot())
                            .writeByte(r.members()).writeByte(r.inCombat()).writeByte(r.shareExp()).writeLong(r.expShared());
                }
            }
            case Outbound.PartyInvitation i -> {
                string(o, i.inviter());
                string(o, i.partyName());
            }
            case Outbound.PartySettings s -> o.writeByte(s.kick()).writeByte(s.invite()).writeByte(s.searchJoin())
                    .writeByte(s.allowed0() ? 1 : 0).writeByte(s.allowed1() ? 1 : 0);
            case Outbound.PartyList l -> {
                o.writeShort(l.parties().size());
                for (Outbound.PartyListed p2 : l.parties()) {
                    o.writeShort(p2.id()).writeByte(p2.size()).writeByte(p2.allowSearchJoin()).writeInt(p2.points());
                }
            }
            case Outbound.ClanInfo i -> {
                string(o, i.name());
                string(o, i.tag());
                string(o, i.leader());
                o.writeByte(i.isLeader() ? 1 : 0).writeByte(i.rows().size());
                for (Outbound.ClanRow r : i.rows()) {
                    string(o, r.username());
                    o.writeByte(r.rank()).writeByte(r.online() ? 1 : 0);
                }
            }
            case Outbound.ClanInvitation i -> {
                string(o, i.inviter());
                string(o, i.clanName());
            }
            case Outbound.ClanSettings s -> o.writeByte(s.kick()).writeByte(s.invite()).writeByte(s.searchJoin())
                    .writeByte(s.allowed0() ? 1 : 0).writeByte(s.allowed1() ? 1 : 0);
            case Outbound.ClanList l -> {
                o.writeShort(l.clans().size());
                for (Outbound.ClanListed c : l.clans()) {
                    o.writeShort(c.id());
                    string(o, c.name());
                    string(o, c.tag());
                    o.writeByte(c.size()).writeByte(c.allowSearchJoin()).writeInt(c.points());
                }
            }
            case Outbound.ExpShared e -> o.writeShort(e.value());
            case Outbound.OpenPkPoints k -> o.writeLong(k.amount());
            case Outbound.AuctionChunk c -> {
                o.writeShort(c.listings().size());
                for (Outbound.AuctionListing l : c.listings()) {
                    o.writeInt(l.auctionId()).writeInt(l.catalogId()).writeInt(l.amountLeft()).writeInt(l.price())
                            .writeByte(l.mine() ? 1 : 0);
                    string(o, l.mine() ? "" : l.seller());
                    o.writeByte(l.hoursLeft());
                }
            }
            case Outbound.Built b -> built(b, o);
            case Outbound.FriendList _, Outbound.Yoptin _, Outbound.WelcomeInfo _, Outbound.PlaySound _, Outbound.TickEnd _ ->
                throw new IllegalArgumentException(p.getClass().getSimpleName() + " is not written as one hosted record");
        }
        return true;
    }

    private static void message(Outbox o, int icon, int type, String text, String sender, String colour) {
        boolean coloured = colour != null && !colour.isEmpty();
        o.writeInt(icon).writeByte(type).writeByte((sender != null ? 1 : 0) | (coloured ? 2 : 0));
        string(o, text);
        string(o, sender == null ? "" : sender);
        string(o, coloured ? colour : "");
    }

    private static void inventory(Outbox o, Outbound.Inventory inv) {
        o.writeByte(inv.items().size());
        for (Outbound.Shown s : inv.items()) {
            item(o, s);
        }
    }

    /** An item as the custom client takes it: its amount 1 where the amount is not sent. */
    private static void item(Outbox o, Outbound.Shown s) {
        o.writeShort(s.id()).writeInt(Math.max(s.amount(), 1)).writeByte((s.wielded() ? 1 : 0) | (s.noted() ? 2 : 0));
    }

    /** An offer; noted only where the custom client is sent the noted byte. */
    private static void offer(Outbox o, List<Outbound.Offered> items, boolean notes) {
        o.writeByte(items.size());
        for (Outbound.Offered i : items) {
            o.writeShort(i.id()).writeInt(i.amount()).writeByte(notes && i.noted() ? 1 : 0);
        }
    }

    private static void flags(Outbox o, boolean[] on) {
        o.writeByte(on.length);
        for (boolean b : on) {
            o.writeByte(b ? 1 : 0);
        }
    }

    /** A private line as the custom client reads it: enciphered, and deciphered again. */
    private static String line(String message) {
        return ChatCipher.decode(ChatCipher.encode(message));
    }

    /**
     * A built packet's record: the trawler's state at its full width, the online list's lines as strings
     * (ActionSender's {@code sendTrawler*}, {@code sendOnlinePlayers}); any other's payload as built.
     */
    private static void built(Outbound.Built b, Outbox o) {
        byte[] p = b.payload();
        switch (b.opcode()) {
            case BUILT_TRAWLER -> {
                o.writeByte(p[0]).writeByte(p[1]);
                o.write(p[1] == 1 ? java.util.Arrays.copyOfRange(p, 2, 8) : new byte[6]);
            }
            case BUILT_ONLINE_LIST -> {
                java.nio.ByteBuffer in = java.nio.ByteBuffer.wrap(p);
                o.writeShort(in.getShort() & 0xFFFF);
                List<Object[]> players = new java.util.ArrayList<>();
                while (in.hasRemaining()) {
                    players.add(new Object[] {line(in), in.getInt(), line(in)});
                }
                o.writeShort(players.size());
                for (Object[] x : players) {
                    string(o, (String) x[0]);
                    o.writeInt((Integer) x[1]);
                    string(o, (String) x[2]);
                }
            }
            default -> o.write(p);
        }
    }

    private static String line(java.nio.ByteBuffer in) {
        int start = in.position();
        while (in.get() != 10) {
            // to the line's end
        }
        return new String(in.array(), start, in.position() - 1 - start, StandardCharsets.UTF_8);
    }

    private static void string(Outbox o, String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        o.writeShort(b.length).write(b);
    }
}
