//! The engine's outbound messages, each one of upstream's outgoing structs (net/rsc/PayloadValidator.java:14-118) as
//! data, which each family's [`Generator`](super::Generator) encodes. A record's comment gives the custom client's
//! layout, which `custom::Generator` writes; bare line numbers are PayloadCustomGenerator.java's.

macro_rules! records {
    ($($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty),* $(,)? })*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Debug, PartialEq, Eq)]
            pub struct $name {
                $($(#[$fmeta])* pub $field: $ty,)*
            }

            super::text::record_text!($name { $($field),* });
        )*
    };
}

macro_rules! outbound {
    ($($name:ident),* $(,)?) => {
        /// An outbound message.
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum Outbound {
            $($name($name),)*
        }

        impl Outbound {
            /// `getClass().getSimpleName()`: the record's name.
            pub fn name(&self) -> &'static str {
                match self {
                    $(Outbound::$name(_) => stringify!($name),)*
                }
            }
        }

        impl super::text::ToValue for Outbound {
            fn to_value(&self) -> super::text::Value {
                match self {
                    $(Outbound::$name(p) => p.to_value(),)*
                }
            }
        }

        impl super::text::FromValue for Outbound {
            fn from_value(v: &super::text::Value) -> Result<Outbound, String> {
                match v {
                    $(super::text::Value::Record(name, _) if name == stringify!($name) => {
                        <$name as super::text::FromValue>::from_value(v).map(Outbound::$name)
                    })*
                    _ => Err(format!("{v:?} is no outbound record")),
                }
            }
        }

        $(
            impl From<$name> for Outbound {
                fn from(p: $name) -> Outbound {
                    Outbound::$name(p)
                }
            }
        )*
    };
}

records! {
    /// An item as a container packet shows it: the amount only for a stack or a note, else 0.
    Shown { id: i32, amount: i32, noted: bool, wielded: bool }

    /// 4 SEND_LOGOUT_REQUEST_CONFIRM, no payload.
    LogoutConfirm {}

    /// 5 SEND_QUESTS, the whole list (PayloadCustomGenerator.java:335-351): flag 0, the count, then per quest its id,
    /// the player's stage and its name.
    Quests { ids: Vec<i32>, stages: Vec<i32>, names: Vec<String> }

    /// 5 SEND_QUESTS, one quest's stage (PayloadCustomGenerator.java:347-350), and once it is complete the whole
    /// list, which is what an authentic client is sent instead, and nothing before (ActionSender.java:1183-1198).
    QuestUpdate { id: i32, stage: i32, list: Option<Quests> }

    /// 25 SEND_WORLD_INFO (PayloadCustomGenerator.java:806-813).
    WorldInfo { server_index: i32, plane_width: i32, plane_height: i32, plane_floor: i32, distance_between_floors: i32 }

    /// 36 SEND_BUBBLE (PayloadCustomGenerator.java:377-382): a telegrab's or Iban blast's bubble, or a teleport's,
    /// at an offset from the player it is sent to (ActionSender.java:1659-1664).
    TeleBubble { grab: bool, dx: i32, dy: i32 }

    /// 134 SEND_STATUS_PROGRESS_BAR (:697-706): 1 shows the bar with its delay and count, 2 hides it, 3 moves it to a
    /// count (ActionSender.java:2013-2033).
    ProgressBar { interface_id: i32, delay: i32, times_repeat: i32 }

    /// 34 SEND_EXPERIENCE_TOGGLE (:310-313).
    ExperienceToggle { frozen: bool }

    /// 42 SEND_BANK_OPEN (PayloadCustomGenerator.java:626-637): the count, the bank size, then each id and amount.
    BankOpen { max_bank_size: i32, items: Vec<Vec<i32>> }

    /// 51 SEND_PRIVACY_SETTINGS (:394-400); the hidden status only 38 and 69 are sent
    /// (Payload69Generator.java:171-178).
    PrivacySettings { block_chat: i32, block_private: i32, block_trade: i32, block_duel: i32, hide_status: i32 }

    /// 53 SEND_INVENTORY (:559-572).
    Inventory { items: Vec<Shown> }

    /// 84 SEND_STOPSLEEP, no payload.
    StopSleep {}

    /// 90 SEND_INVENTORY_UPDATEITEM (:579-595). An empty slot (`id` and `amount` both 0) is written as three zero
    /// fields.
    InventoryUpdateItem { slot: i32, item: Shown }

    /// 109 SEND_IGNORE_LIST (:538-548): each name and former name twice.
    IgnoreList { names: Vec<String>, former_names: Vec<String> }

    /// 111 SEND_ON_TUTORIAL (:193-196).
    OnTutorial { on_tutorial: bool }

    /// 113 SEND_IRONMAN (:708-717): the details only for action 0.
    IronMan { interface_id: i32, action: i32, r#type: i32, restriction: i32 }

    /// 114 SEND_FATIGUE (:365-370): percent, then the authentic 750ths, of `MAX_FATIGUE` 150,000.
    Fatigue { server_fatigue: i32 }

    /// 115 SEND_ON_BLACK_HOLE (:198-201).
    OnBlackHole { on_black_hole: bool }

    /// 123 SEND_INVENTORY_REMOVE_ITEM (:574-577).
    InventoryRemoveItem { slot: i32 }

    /// 129 SEND_COMBAT_STYLE (:353-356).
    CombatStyle { style: i32 }

    /// 131 SEND_SERVER_MESSAGE (:732-746), with no sender: icon, type, the "has sender" flag, the text.
    ServerMessage { icon: i32, r#type: i32, message: String }

    /// 131 SEND_SERVER_MESSAGE (:732-746) with a sender: the name twice, as every recording has it
    /// (ActionSender.java:1241-1263).
    ServerMessageFrom { icon: i32, r#type: i32, message: String, sender: String }

    /// 131 SEND_SERVER_MESSAGE in full (ActionSender.java:1241-1263, PayloadCustomGenerator.java:732-746): the
    /// sender's name twice when there is one, then the colour string when it is neither none nor empty.
    ServerMessageColoured { icon: i32, r#type: i32, message: String, sender: Option<String>, colour: Option<String> }

    /// 222 SEND_BOX for a big box, else 89 SEND_BOX2: the message (ActionSender.java:157-162,
    /// PayloadCustomGenerator.java:177-182).
    Box { big: bool, message: String }

    /// 132 SEND_AUCTION_PROGRESS, 0: the auction list cleared (OpenMarketTask.java:22-24).
    AuctionClear {}

    /// One listing as a chunk carries it (OpenMarketTask.java:70-83): the seller's name only when it is not the
    /// viewer's own, the hours left as a byte.
    AuctionListing {
        auction_id: i32,
        catalog_id: i32,
        amount_left: i32,
        price: i32,
        mine: bool,
        seller: Option<String>,
        hours_left: i32,
    }

    /// 132 SEND_AUCTION_PROGRESS, 1: a chunk of listings, its count a short (OpenMarketTask.java:45-91).
    AuctionChunk { listings: Vec<AuctionListing> }

    /// An offered item as the trade screens show it: catalog id, amount, noted.
    Offered { id: i32, amount: i32, noted: bool }

    /// 92 SEND_TRADE_WINDOW (:402-405): the other player's server index.
    TradeWindow { server_index: i32 }

    /// 128 SEND_TRADE_CLOSE, no payload.
    TradeClose {}

    /// 15 SEND_TRADE_ACCEPTED, or 162 SEND_TRADE_OTHER_ACCEPTED (:407-411): one byte.
    TradeAccept { other: bool, accepted: bool }

    /// 97 SEND_TRADE_OTHER_ITEMS (:438-459): the other player's offer, then this player's; each item's id, a noted
    /// byte on a bank-notes world, the amount.
    TradeItems { theirs: Vec<Offered>, mine: Vec<Offered>, notes: bool }

    /// 20 SEND_TRADE_OPEN_CONFIRM (:413-436): the other player's name, their offer, then this player's; each side's
    /// noted byte as the sender put it in.
    TradeConfirm { with: String, theirs: Vec<Offered>, their_notes: bool, mine: Vec<Offered>, my_notes: bool }

    /// 176 SEND_DUEL_WINDOW (PayloadCustomGenerator.java:462-465): the other player's server index.
    DuelWindow { server_index: i32 }

    /// 225 SEND_DUEL_CLOSE, no payload.
    DuelClose {}

    /// 30 SEND_DUEL_SETTINGS (:481-487): no retreat, no magic, no prayer, no weapons, a byte each.
    DuelSettings { options: Vec<bool> }

    /// 210 SEND_DUEL_ACCEPTED, or 253 SEND_DUEL_OTHER_ACCEPTED (:489-493): the flag.
    DuelAccept { other: bool, accepted: bool }

    /// 6 SEND_DUEL_OPPONENTS_ITEMS (:467-479): the other side's stake, the noted byte on a world with notes.
    DuelOpponentItems { items: Vec<Offered>, notes: bool }

    /// One member's row in a party packet, as `ActionSender.sendParty` fills it (ActionSender.java:2344-2359).
    PartyRow {
        username: String,
        rank: i32,
        online: bool,
        hits: i32,
        max_hits: i32,
        combat_level: i32,
        skull: i32,
        dead: i32,
        share_loot: i32,
        members: i32,
        in_combat: i32,
        share_exp: i32,
        exp_shared: i64,
    }

    /// 116 SEND_PARTY, 0 (PayloadCustomGenerator.java:924-946): the leader, whether this player leads, then each
    /// member.
    PartyInfo { leader: String, is_leader: bool, rows: Vec<PartyRow> }

    /// 116 SEND_PARTY, 1: the party left (ActionSender.java:2415-2419).
    PartyLeave {}

    /// 116 SEND_PARTY, 2 (PayloadCustomGenerator.java:946-949): who invites, then the party's name.
    PartyInvitation { inviter: String, party_name: String }

    /// A party in the list: its size and search-join setting.
    PartyListed { id: i32, size: i32, allow_search_join: i32, points: i32 }

    /// 116 SEND_PARTY_LIST, 4 (PayloadCustomGenerator.java:953-964): each party, numbered from 1.
    PartyList { parties: Vec<PartyListed> }

    /// 116 SEND_PARTY_SETTINGS (PayloadCustomGenerator.java:966-973, ActionSender.java:2448-2457): 3, the three
    /// settings, two allowances.
    PartySettings { kick: i32, invite: i32, search_join: i32, allowed0: bool, allowed1: bool }

    /// One member's row in the clan packet, as `ActionSender.sendClan` fills it (ActionSender.java:2313-2318).
    ClanRow { username: String, rank: i32, online: bool }

    /// 112 SEND_CLAN, 0 (PayloadCustomGenerator.java:878-892, ActionSender.java:2299-2320): the clan's name, tag and
    /// leader, whether this player leads, then each member.
    ClanInfo { name: String, tag: String, leader: String, is_leader: bool, rows: Vec<ClanRow> }

    /// 112 SEND_CLAN, 1: the clan left (ActionSender.java:2409-2413).
    ClanLeave {}

    /// 112 SEND_CLAN, 2 (PayloadCustomGenerator.java:893-896, ActionSender.java:2421-2427): who invites, then the
    /// clan's name.
    ClanInvitation { inviter: String, clan_name: String }

    /// A clan in the list.
    ClanListed { id: i32, name: String, tag: String, size: i32, allow_search_join: i32, points: i32 }

    /// 112 SEND_CLAN_LIST, 4 (PayloadCustomGenerator.java:899-912, ActionSender.java:2363-2385): each clan, numbered
    /// from 1.
    ClanList { clans: Vec<ClanListed> }

    /// 112 SEND_CLAN_SETTINGS (PayloadCustomGenerator.java:914-922, ActionSender.java:2437-2446): 3, the three
    /// settings, two allowances.
    ClanSettings { kick: i32, invite: i32, search_join: i32, allowed0: bool, allowed1: bool }

    /// 98 SEND_EXPSHARED (PayloadCustomGenerator.java:315-318).
    ExpShared { value: i32 }

    /// 172 SEND_DUEL_CONFIRMWINDOW (:495-523): the other player's name, their stake, then this player's, then the
    /// four options.
    DuelConfirm { with: String, theirs: Vec<Offered>, mine: Vec<Offered>, notes: bool, options: Vec<bool> }

    /// 147 SEND_NPC_KILLS (:769-774).
    NpcKills { total: i32, recent_npc_id: i32, recent_kills: i32 }

    /// 149 SEND_FRIEND_UPDATE (:529-536): the world name only when there is one.
    ///
    /// `world_number`: the number of the world the friend is on when that is another world of the deployment, which
    /// a client before 205 is sent where upstream would send its own world's (ActionSender.java:615-618); else 0.
    FriendUpdate { name: String, former_name: String, online_status: i32, world_name: String, world_number: i32 }

    /// 237 SEND_UPDATE_IGNORE_LIST_BECAUSE_NAME_CHANGE (PayloadCustomGenerator.java:550-557,
    /// Payload235Generator.java:411-418): an ignored player renamed, the new name and the old twice each.
    IgnoreRenamed { name: String, former_name: String, update_existing: bool }

    /// `sendFriendList`: the whole list at login, each friend as [`FriendUpdate`] has it. A client before 205 is sent
    /// it in one SEND_FRIEND_LIST, every other one update per friend (ActionSender.java:510-573). The custom
    /// generator has no opcode for SEND_FRIEND_LIST; this is 203's.
    FriendList { friends: Vec<FriendUpdate> }

    /// 131 SEND_SERVER_MESSAGE, the trade request the other player is shown (PlayerTradeHandler.java:175-179): past
    /// 204 a TRADE message (6) with the sender's name and icon and no text, which every generator but the
    /// 204-and-below ones writes as [`ServerMessageFrom`]; up to 204 an INVENTORY message,
    /// "`<name>: wishes to trade with you`".
    TradeRequest { icon: i32, sender: String }

    /// 150 SEND_BANK_PRESET (:645-673): per slot an item, or `ItemId.NOTHING` (-1) as one byte; the amount only when
    /// above 0.
    BankPreset { slot: i32, inventory: Vec<Option<Shown>>, equipment: Vec<Option<Shown>> }

    /// 153 SEND_EQUIPMENT_STATS (:320-333): five bytes, then the same five as ints.
    EquipmentStats { armour: i32, aim: i32, power: i32, magic: i32, prayer: i32 }

    /// 156 SEND_STATS (:213-294): every current level, every max level, every experience, the quest points. The
    /// arrays are in the order the generator writes, which is skill id order for the authentic eighteen and then
    /// runecraft and harvesting. `pray_drain` and `influence` are `StatInfoStruct`'s `hasPrayDrain` and
    /// `computedInfluence`, which `sendStats` fills from the world's settings (ActionSender.java:1648-1653).
    ///
    /// Every generator but 69's writes the prayer and the magic through the struct's getters, which mix in the good
    /// and evil prayers' and magics' fields; no world of the authentic table has those skills, so each is the
    /// struct's default 1 (StatInfoStruct.java:35-55), and the levels show as the `shown` methods give them. Their
    /// experience getters take the unsigned higher of the experience and 0, which is the experience
    /// (StatInfoStruct.java:202-216, MathUtil.java:5-7).
    Stats { current: Vec<i32>, max: Vec<i32>, xp: Vec<i64>, quest_points: i32, pray_drain: bool, influence: i32 }

    /// 33 SEND_EXPERIENCE (ActionSender.java:1366-1371, Payload235Generator.java:237-241): a stat's experience alone.
    Experience { skill: i32, xp: i64 }

    /// 159 SEND_STAT (:296-302).
    Stat { skill: i32, current: i32, max: i32, xp: i64 }

    /// 120 SEND_PRIVATE_MESSAGE (PayloadCustomGenerator.java:748-754): the sender twice, its icon, the enciphered
    /// line. A 235 client's carries the sender's world and the server's count of private messages too
    /// (ActionSender.java:1296-1297, Payload235Generator.java:517-533).
    PrivateMessage {
        name: String,
        former_name: String,
        icon: i32,
        icon_authentic: i32,
        message: String,
        world_number: i32,
        sent_count: i32,
    }

    /// 120 SEND_PRIVATE_MESSAGE of a global chat line read as a private one (ActionSender.java:1291-1320): the custom
    /// client's from `Global$` and the sender's name; an authentic client's from `Global$`, the sender named in
    /// colour before the line, with the sender's authentic icon.
    GlobalPrivateMessage {
        sender: String,
        icon: i32,
        icon_authentic: i32,
        message: String,
        world_number: i32,
        sent_count: i32,
    }

    /// 87 SEND_PRIVATE_MESSAGE_SENT (PayloadCustomGenerator.java:756-760): the recipient and the enciphered line.
    PrivateMessageSent { name: String, message: String }

    /// 148 SEND_OPENPK_POINTS (PayloadCustomGenerator.java:776-779).
    OpenPkPoints { amount: i64 }

    /// 144 SEND_OPENPK_POINTS_TO_GP_RATIO, no payload: the client's points-for-coins screen
    /// (ActionSender.java:468-471).
    OpenPkPointsToGpRatio {}

    /// SEND_YOPTIN, no payload: only 69's map has it (Payload69Generator.java:35, :90), so no custom opcode names it
    /// and every other family is sent nothing.
    Yoptin {}

    /// 183 SEND_CANT_LOGOUT, no payload.
    CantLogout {}

    /// 182 SEND_WELCOME_INFO (:792-804): the recovery field is 14 less the days, within 14 days of a change.
    WelcomeInfo { last_ip: String, days_since_login: i32, days_since_recovery_change: i32 }

    /// 118 SEND_KILL_ANNOUNCEMENT, the kill feed (PayloadCustomGenerator.java:762-767).
    KillAnnouncement { victim: String, attacker: String, kill_type: i32 }

    /// 101 SEND_SHOP_OPEN (PayloadCustomGenerator.java:675-688): the size, the general flag, the sell and buy
    /// modifiers and the stock sensitivity, then per item its id, amount and base amount.
    ShopOpen {
        general: bool,
        sell_modifier: i32,
        buy_modifier: i32,
        stock_sensitivity: i32,
        ids: Vec<i32>,
        amounts: Vec<i32>,
        base_amounts: Vec<i32>,
    }

    /// 204 SEND_PLAY_SOUND (:372-375): the sound's name.
    PlaySound { name: String }

    /// 206 SEND_PRAYERS_ACTIVE (:358-363).
    PrayersActive { active: Vec<bool> }

    /// 248, the lockstep bundle's end (reference Player.java:2579-2591), no payload.
    TickEnd {}

    /// 249 SEND_BANK_UPDATE (:638-643): an emptied slot reads id 0 for the custom client (ActionSender.java:1999).
    BankUpdate { slot: i32, id: i32, amount: i32 }

    /// 53 SEND_INVENTORY after a bank withdraw, which only the custom client is sent (Bank.java:627-629).
    InventoryAfterWithdraw { inventory: Inventory }

    /// A skill's experience changed (Skills.java:236-242): the custom client is sent the whole stat, 159 SEND_STAT;
    /// an authentic client the experience, 33 SEND_EXPERIENCE.
    ExperienceChange { skill: i32, current: i32, max: i32, xp: i64 }

    /// 250 SEND_UNLOCKED_APPEARANCES (:976-1006): six counts, then one bit per entry; only skin colours vary.
    UnlockedAppearances { skin_colours: Vec<bool> }

    /// 254 SEND_EQUIPMENT (:597-607): the count, then per worn item its slot, id and a stack's amount.
    Equipment { count: i32, worn: Vec<Vec<i32>> }

    /// 255 SEND_EQUIPMENT_UPDATE (:609-619): an empty slot is id 0xFFFF and no amount.
    EquipmentUpdate { slot: i32, id: i32, amount: i32 }

    /// 240 SEND_GAME_SETTINGS (ActionSender.java:640-687, PayloadCustomGenerator.java:204-209): the three game
    /// settings, then the custom client's options as `custom` holds them, which a 235 client is not sent
    /// (Payload235Generator.java:284-289). The PK mode and the changes of it left only 38 and 69 are sent
    /// (Payload69Generator.java:163-169).
    GameSettings { camera: i32, mouse: i32, sound: i32, custom: Vec<u8>, pk_mode: i32, pk_changes: i32 }

    /// 245 SEND_OPTIONS_MENU_OPEN (ActionSender.java:1203-1222, PayloadCustomGenerator.java:184-191): the count and
    /// each option; a 235 client is sent the first five (Payload235Generator.java:145-152).
    Menu { options: Vec<String> }

    /// 244 SEND_SLEEP_FATIGUE (ActionSender.java:495-502): the fatigue as the custom client's bytes, or a 235
    /// client's 750ths.
    SleepFatigue { server_fatigue: i32, custom: Vec<u8> }

    /// 52 SEND_SYSTEM_UPDATE (ActionSender.java:1976-1980), resent every ten ticks of the shutdown event
    /// (Server.java:986-996): the whole seconds left, which the custom client is sent in fiftieths over 32, and the
    /// ticks left, which a client of 196 to 235 is sent (catalogue P7), a deliberate deviation (design §2, U46).
    SystemUpdate { seconds: i32, ticks_left: i32 }

    /// A packet whose payload every family's generator writes as it is: no payload, or the sleep screen's image.
    Built { opcode: i32, payload: Vec<u8> }
}

outbound! {
    LogoutConfirm, Quests, QuestUpdate, WorldInfo, TeleBubble, ProgressBar, ExperienceToggle, BankOpen,
    PrivacySettings, Inventory, StopSleep, InventoryUpdateItem, IgnoreList, OnTutorial, IronMan, Fatigue, OnBlackHole,
    InventoryRemoveItem, CombatStyle, ServerMessage, ServerMessageFrom, ServerMessageColoured, Box, AuctionClear,
    AuctionChunk, TradeWindow, TradeClose, TradeAccept, TradeItems, TradeConfirm, DuelWindow, DuelClose, DuelSettings,
    DuelAccept, DuelOpponentItems, PartyInfo, PartyLeave, PartyInvitation, PartyList, PartySettings, ClanInfo,
    ClanLeave, ClanInvitation, ClanList, ClanSettings, ExpShared, DuelConfirm, NpcKills, FriendUpdate, IgnoreRenamed,
    FriendList, TradeRequest, BankPreset, EquipmentStats, Stats, Experience, Stat, PrivateMessage,
    GlobalPrivateMessage, PrivateMessageSent, OpenPkPoints, OpenPkPointsToGpRatio, Yoptin, CantLogout, WelcomeInfo,
    KillAnnouncement, ShopOpen, PlaySound, PrayersActive, TickEnd, BankUpdate, InventoryAfterWithdraw,
    ExperienceChange, UnlockedAppearances, Equipment, EquipmentUpdate, GameSettings, Menu, SleepFatigue, SystemUpdate,
    Built,
}

impl Outbound {
    /// The `OpcodeOut` it is, by the custom generator's opcode for it.
    pub fn opcode(&self) -> i32 {
        match self {
            Outbound::LogoutConfirm(_) => 4,
            Outbound::Quests(_) | Outbound::QuestUpdate(_) => 5,
            Outbound::WorldInfo(_) => 25,
            Outbound::TeleBubble(_) => 36,
            Outbound::ProgressBar(_) => 134,
            Outbound::ExperienceToggle(_) => 34,
            Outbound::BankOpen(_) => 42,
            Outbound::PrivacySettings(_) => 51,
            Outbound::Inventory(_) | Outbound::InventoryAfterWithdraw(_) => 53,
            Outbound::StopSleep(_) => 84,
            Outbound::InventoryUpdateItem(_) => 90,
            Outbound::IgnoreList(_) => 109,
            Outbound::OnTutorial(_) => 111,
            Outbound::IronMan(_) => 113,
            Outbound::Fatigue(_) => 114,
            Outbound::OnBlackHole(_) => 115,
            Outbound::InventoryRemoveItem(_) => 123,
            Outbound::CombatStyle(_) => 129,
            Outbound::ServerMessage(_)
            | Outbound::ServerMessageFrom(_)
            | Outbound::ServerMessageColoured(_)
            | Outbound::TradeRequest(_) => 131,
            Outbound::Box(b) => {
                if b.big {
                    222
                } else {
                    89
                }
            }
            Outbound::AuctionClear(_) | Outbound::AuctionChunk(_) => 132,
            Outbound::TradeWindow(_) => 92,
            Outbound::TradeClose(_) => 128,
            Outbound::TradeAccept(t) => {
                if t.other {
                    162
                } else {
                    15
                }
            }
            Outbound::TradeItems(_) => 97,
            Outbound::TradeConfirm(_) => 20,
            Outbound::DuelWindow(_) => 176,
            Outbound::DuelClose(_) => 225,
            Outbound::DuelSettings(_) => 30,
            Outbound::DuelAccept(d) => {
                if d.other {
                    253
                } else {
                    210
                }
            }
            Outbound::DuelOpponentItems(_) => 6,
            Outbound::PartyInfo(_)
            | Outbound::PartyLeave(_)
            | Outbound::PartyInvitation(_)
            | Outbound::PartyList(_)
            | Outbound::PartySettings(_) => 116,
            Outbound::ClanInfo(_)
            | Outbound::ClanLeave(_)
            | Outbound::ClanInvitation(_)
            | Outbound::ClanList(_)
            | Outbound::ClanSettings(_) => 112,
            Outbound::ExpShared(_) => 98,
            Outbound::DuelConfirm(_) => 172,
            Outbound::NpcKills(_) => 147,
            Outbound::FriendUpdate(_) => 149,
            Outbound::IgnoreRenamed(_) => 237,
            Outbound::FriendList(_) => 71,
            Outbound::BankPreset(_) => 150,
            Outbound::EquipmentStats(_) => 153,
            Outbound::Stats(_) => 156,
            Outbound::Experience(_) => 33,
            Outbound::Stat(_) | Outbound::ExperienceChange(_) => 159,
            Outbound::PrivateMessage(_) | Outbound::GlobalPrivateMessage(_) => 120,
            Outbound::PrivateMessageSent(_) => 87,
            Outbound::OpenPkPoints(_) => 148,
            Outbound::OpenPkPointsToGpRatio(_) => 144,
            Outbound::Yoptin(_) => -1,
            Outbound::CantLogout(_) => 183,
            Outbound::WelcomeInfo(_) => 182,
            Outbound::KillAnnouncement(_) => 118,
            Outbound::ShopOpen(_) => 101,
            Outbound::PlaySound(_) => 204,
            Outbound::PrayersActive(_) => 206,
            Outbound::TickEnd(_) => 248,
            Outbound::BankUpdate(_) => 249,
            Outbound::UnlockedAppearances(_) => 250,
            Outbound::Equipment(_) => 254,
            Outbound::EquipmentUpdate(_) => 255,
            Outbound::GameSettings(_) => 240,
            Outbound::Menu(_) => 245,
            Outbound::SleepFatigue(_) => 244,
            Outbound::SystemUpdate(_) => 52,
            Outbound::Built(b) => b.opcode,
        }
    }
}

/// `s` cut to its first `n` characters as Java counts them, UTF-16 units.
fn first(s: &str, n: usize) -> String {
    let mut units = 0;
    let mut end = 0;
    for (at, c) in s.char_indices() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        end = at + c.len_utf8();
    }
    s[..end].to_string()
}

/// `l`'s first `n` entries.
fn first_of<T: Clone>(l: &[T], n: usize) -> Vec<T> {
    l[..l.len().min(n)].to_vec()
}

impl Outbound {
    /// How far [`Outbound::cut`] cuts it: the characters of its text or the entries of its list; 0 for one it cannot.
    pub fn extent(&self) -> usize {
        match self {
            Outbound::ServerMessage(m) => m.message.encode_utf16().count(),
            Outbound::ServerMessageFrom(m) => m.message.encode_utf16().count(),
            Outbound::ServerMessageColoured(m) => m.message.encode_utf16().count(),
            Outbound::Box(b) => b.message.encode_utf16().count(),
            Outbound::IgnoreList(l) => l.names.len(),
            Outbound::FriendList(l) => l.friends.len(),
            Outbound::PartyInfo(p) => p.rows.len(),
            Outbound::PartyList(p) => p.parties.len(),
            Outbound::ClanInfo(c) => c.rows.len(),
            Outbound::ClanList(c) => c.clans.len(),
            Outbound::Menu(m) => m.options.len(),
            _ => 0,
        }
    }

    /// It with its text cut to its first `n` characters, or its list to its first `n` entries, for a client whose
    /// read buffer does not hold it whole; none for one that cannot be cut. A deliberate deviation (design §2, U258).
    pub fn cut(&self, n: usize) -> Option<Outbound> {
        Some(match self {
            Outbound::ServerMessage(m) => ServerMessage { message: first(&m.message, n), ..m.clone() }.into(),
            Outbound::ServerMessageFrom(m) => ServerMessageFrom { message: first(&m.message, n), ..m.clone() }.into(),
            Outbound::ServerMessageColoured(m) => {
                ServerMessageColoured { message: first(&m.message, n), ..m.clone() }.into()
            }
            Outbound::Box(b) => Box { message: first(&b.message, n), ..b.clone() }.into(),
            Outbound::IgnoreList(l) => {
                IgnoreList { names: first_of(&l.names, n), former_names: first_of(&l.former_names, n) }.into()
            }
            Outbound::FriendList(l) => FriendList { friends: first_of(&l.friends, n) }.into(),
            Outbound::PartyInfo(p) => PartyInfo { rows: first_of(&p.rows, n), ..p.clone() }.into(),
            Outbound::PartyList(p) => PartyList { parties: first_of(&p.parties, n) }.into(),
            Outbound::ClanInfo(c) => ClanInfo { rows: first_of(&c.rows, n), ..c.clone() }.into(),
            Outbound::ClanList(c) => ClanList { clans: first_of(&c.clans, n) }.into(),
            Outbound::Menu(m) => Menu { options: first_of(&m.options, n) }.into(),
            _ => return None,
        })
    }
}

impl Stats {
    /// `Skill.PRAYER` and `Skill.MAGIC` of the authentic table.
    pub const PRAYER: usize = 5;
    pub const MAGIC: usize = 6;

    /// `getCurrentPrayer` (StatInfoStruct.java:144-148): the level, at least 1; a level of 0 or less is 0 where the
    /// world has prayers.
    pub fn shown_current_prayer(&self) -> i32 {
        let level = self.current[Stats::PRAYER];
        if !self.pray_drain || level.min(1) > 0 { level.max(1) } else { 0 }
    }

    /// `getCurrentMagic` (StatInfoStruct.java:158-160): the level, at least 1.
    pub fn shown_current_magic(&self) -> i32 {
        self.current[Stats::MAGIC].max(1)
    }

    /// `getMaxPrayer` (StatInfoStruct.java:174-176).
    pub fn shown_max_prayer(&self) -> i32 {
        self.max[Stats::PRAYER].max(1)
    }

    /// `getMaxMagic` (StatInfoStruct.java:186-188).
    pub fn shown_max_magic(&self) -> i32 {
        self.max[Stats::MAGIC].max(1)
    }

    /// The current level of `skill` as the getters show it.
    pub fn shown_current(&self, skill: usize) -> i32 {
        match skill {
            Stats::PRAYER => self.shown_current_prayer(),
            Stats::MAGIC => self.shown_current_magic(),
            _ => self.current[skill],
        }
    }

    /// The max level of `skill` as the getters show it.
    pub fn shown_max(&self, skill: usize) -> i32 {
        match skill {
            Stats::PRAYER => self.shown_max_prayer(),
            Stats::MAGIC => self.shown_max_magic(),
            _ => self.max[skill],
        }
    }
}

use super::text::{FromValue, ToValue, Value};

super::text::lists!(
    AuctionListing,
    ClanListed,
    ClanRow,
    FriendUpdate,
    Offered,
    Option<Shown>,
    PartyListed,
    PartyRow,
    Shown
);
