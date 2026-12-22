package fastrsc.server.player;

import fastrsc.server.Settings;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.Frame;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.MalformedPacket;

/**
 * The custom client's packets from a player in the world, parsed as {@code PayloadCustomParser} parses
 * them (parsers/impl/PayloadCustomParser.java) and handled as {@code PayloadProcessorManager} binds them.
 * Every op upstream binds has its handler here (PayloadProcessorManager.java:22-134).
 */
public final class Packets {

    /**
     * {@code GameSettingHandler}'s cache settings from index 4 on (GameSettingHandler.java:18-107): an
     * Integer of the value, or a Boolean of {@code value == 1}; null for an index it ignores.
     */
    private static final String[] SETTING_KEYS = new String[47];
    private static final boolean[] SETTING_INT = new boolean[47];

    static {
        String[][] table = {
            {"4", "i", "setting_android_longpress"}, {"7", "b", "setting_android_holdnchoose"}, {"8", "b", "block_tab_messages"},
            {"9", "i", "setting_block_global"}, {"10", "b", "p_xp_notifications_enabled"}, {"11", "b", "p_block_invites"},
            {"16", "i", "setting_volume_function"}, {"17", "i", "setting_swipe_rotate_mode"}, {"18", "i", "setting_swipe_scroll_mode"},
            {"19", "i", "setting_press_delay"}, {"20", "i", "setting_font_size"}, {"21", "b", "setting_hold_choose"},
            {"22", "i", "setting_swipe_zoom_mode"}, {"23", "i", "setting_last_zoom"}, {"24", "b", "setting_batch_progressbar"},
            {"25", "b", "setting_experience_drops"}, {"26", "b", "setting_showroof"}, {"27", "b", "setting_showfog"},
            {"28", "i", "setting_ground_items"}, {"29", "b", "setting_auto_messageswitch"}, {"30", "b", "setting_side_menu"},
            {"31", "b", "setting_kill_feed"}, {"32", "i", "setting_fightmode_selector"}, {"33", "i", "setting_experience_counter"},
            {"34", "b", "setting_inventory_count"}, {"35", "b", "setting_floating_nametags"}, {"36", "b", "party_block_invites"},
            {"37", "b", "android_inv_toggle"}, {"38", "b", "show_npc_kc"}, {"39", "b", "custom_ui"}, {"40", "b", "setting_hide_login_box"},
            {"41", "b", "setting_block_global_friend"}, {"42", "b", "setting_showunderground_flicker"}, {"43", "i", "setting_status_bar"},
            {"44", "b", "show_recent_npc_kc"}, {"45", "b", "setting_ground_item_names"}, {"46", "b", "want_nature_rune_protection"},
        };
        for (String[] row : table) {
            int i = Integer.parseInt(row[0]);
            SETTING_KEYS[i] = row[2];
            SETTING_INT[i] = row[1].equals("i");
        }
    }

    private final GameWorld world;
    private final WorldEntry entry;
    private final Walking walking;
    private final Commands commands;
    private final Equip equip;
    private final Chat chat;
    private final GlobalChat globalChat;

    private final fastrsc.server.action.Actions actions;
    private final Trades trades;
    private final Duels duels;
    private final Interactions interactions;
    private final fastrsc.server.combat.Combat combat;
    private final Items items;
    private final BankPackets bank;
    private final Shops shops;
    private final NewPlayer newPlayer;
    private final ItemActions itemActions;
    private final ItemUse itemUse;
    private final java.util.Map<String, fastrsc.server.action.Content.Native> natives;
    private final Friends friends;
    private final Clans clans;
    private final Points points;
    /** The party options, set by the server once its player list exists. */
    public Parties parties;
    private final long securityChangeMillis;
    private final boolean passwordChanges;

    public Packets(GameWorld world, Settings settings, WorldEntry entry, Walking walking, fastrsc.server.action.Actions actions,
            java.util.function.IntFunction<Player> byIndex, java.util.function.Predicate<Player> online,
            java.util.function.Consumer<Player> save) {
        this.world = world;
        this.entry = entry;
        this.walking = walking;
        this.actions = actions;
        this.securityChangeMillis = settings.securityChangeSeconds() * 1000L;
        this.passwordChanges = settings.passwordChanges();
        Items items = new Items(world, entry);
        this.items = items;
        this.bank = new BankPackets(world, entry, items, actions, save);
        this.shops = new Shops(world, items, actions);
        this.newPlayer = new NewPlayer(world, entry, items);
        this.commands = new Commands(world, settings, new TestSetup(world, entry, items));
        this.natives = java.util.Map.of("com.openrsc.server.plugins.authentic.commands.TestSetup", commands.testSetup());
        this.equip = new Equip(world, items, actions);
        this.chat = new Chat(world);
        this.friends = new Friends(world, entry);
        this.globalChat = new GlobalChat(world, entry, chat, friends);
        this.clans = new Clans(world);
        this.points = new Points(world, items);
        friends.globalChat = globalChat;
        friends.clans = clans;
        newPlayer.friends = friends;
        this.trades = new Trades(world, actions, items, byIndex, online);
        this.duels = new Duels(world, actions, items, entry, byIndex);
        this.combat = new fastrsc.server.combat.Combat(world, actions, new fastrsc.server.combat.Combat.Gear() {
            public boolean equipped(Player p, int id) {
                return items.hasEquipped(p, id);
            }

            public int[] points(Player p) {
                fastrsc.server.protocol.Outbound.EquipmentStats s = entry.equipmentStats(p);
                return new int[] {s.aim(), s.power(), s.armour()};
            }

            public int weapon(Player p) {
                if (world.config.custom().wantEquipmentTab()) {
                    fastrsc.server.model.player.Item w = p.equipment[4];
                    return w == null ? -1 : w.id;
                }
                for (fastrsc.server.model.player.Item i : p.inventory) {
                    if (i.wielded && items.def(i.id).wornItemIndex() == 4) {
                        return i.id;
                    }
                }
                return -1;
            }
        }, byIndex, settings.testCapability());
        this.interactions = new Interactions(world, actions, byIndex, items, combat);
        duels.combat = combat;
        this.itemActions = new ItemActions(world, actions, items);
        this.itemUse = new ItemUse(world, actions, items);
        world.runDropEvent = pl -> itemActions.runDropEvent(pl, true);
        world.crowns = new Crowns(world, items);
        triggers(new fastrsc.server.action.CoreTriggers(world, combat, items, natives));
    }

    /** The plugin seam in use. */
    public fastrsc.server.action.Triggers triggers() {
        return interactions.triggers();
    }

    /** The plugin seam every handler hands its triggers to: the content's registry, or the core's stand-in. */
    public void triggers(fastrsc.server.action.Triggers t) {
        world.changeZone = p -> t.handle(fastrsc.server.action.Triggers.Trigger.WINE_FERMENT, p);
        walking.triggers(t);
        interactions.triggers(t);
        commands.triggers(t);
        equip.triggers(t);
        itemActions.triggers(t);
        itemUse.triggers(t);
    }

    /** The shop screens and their packets, for content's {@code showShop} and {@code setAccessingShop}. */
    public Shops shops() {
        return shops;
    }

    public Spells spells() {
        return interactions.spells;
    }

    public Items items() {
        return items;
    }

    /** The plugin classes the engine implements, by upstream class name. */
    public java.util.Map<String, fastrsc.server.action.Content.Native> natives() {
        return natives;
    }

    /** {@code Equipment.hasEquipped}. */
    public boolean equipped(Player p, int id) {
        return items.hasEquipped(p, id);
    }

    public fastrsc.server.combat.Combat combat() {
        return combat;
    }

    /** The clans, for content's clan commands. */
    public Clans clans() {
        return clans;
    }

    public GlobalChat globalChat() {
        return globalChat;
    }

    /** Public chat's filter and casing, which content's commands use too. */
    public Chat chat() {
        return chat;
    }

    public Friends friends() {
        return friends;
    }

    Trades trades() {
        return trades;
    }

    /** {@code Player.skipTutorial}, for the tutorial's skip by Peter Skippin. */
    public void skipTutorial(Player p) {
        newPlayer.skipTutorial(p);
    }

    /** {@code Duel.dropOnDeath}, for a death in a duel. */
    public void duelDropOnDeath(Player p) {
        duels.dropOnDeath(p);
    }

    /** The RSA decryption of the login pair, which the 235 security blocks need. */
    public java.util.function.UnaryOperator<byte[]> rsa = b -> {
        throw new IllegalStateException("no RSA key");
    };

    /** What the parsers read beyond the packet, pointed at the player whose packet is parsed. Game thread. */
    private final Context context = new Context();

    private final class Context implements fastrsc.server.protocol.ParseContext {
        Player p;

        public boolean loggedIn() {
            return p.loggedIn;
        }

        public boolean duelDeclinable() {
            return Duels.isDecline(p);
        }

        public boolean wantBankNotes() {
            return world.config.bank().wantBankNotes();
        }

        public boolean wantDropX() {
            return world.config.custom().wantDropX();
        }

        public boolean wantEquipmentTab() {
            return world.config.custom().wantEquipmentTab();
        }

        public byte[] decryptRsa(byte[] block) {
            return rsa.apply(block);
        }

        public boolean securityChangeAllowed(Inbound.Op op) {
            return switch (op) {
                case CHANGE_PASS -> passwordChangeOpen(p) && Packets.this.securityChangeAllowed(p, op);
                case SET_RECOVERY -> p.changingRecovery && Packets.this.securityChangeAllowed(p, op);
                default -> true;
            };
        }

        public int sessionId() {
            return p.sessionId;
        }

        public fastrsc.server.protocol.JagWords jagWords() {
            return jagWords;
        }
    }

    /** The data root's jag words, which a 115 client's chat is decoded with. */
    public fastrsc.server.protocol.JagWords jagWords = fastrsc.server.protocol.JagWords.NONE;

    /**
     * One packet, as {@code Player.processIncomingPackets} takes it (Player.java:2486-2525): parsed by the player's
     * family, nothing more for a null, else the menu cancelled unless the op keeps it (PayloadProcessorManager.java:174-188),
     * then its handler. A packet the parser throws on throws before anything is handled.
     */
    public void handle(Player p, Frame f) {
        if (f.relabel()) {
            f = relabelled(p, f);
        }
        context.p = p;
        Inbound in;
        int duel = (world.inbound != null && context.duelDeclinable() ? fastrsc.server.ops.InboundLog.DUEL_DECLINABLE : 0)
                | (f.map() ? fastrsc.server.ops.InboundLog.MAP : 0) | (f.hosted() ? fastrsc.server.ops.InboundLog.HOSTED : 0);
        try {
            // A map control's command is the custom client's, whatever the session's family:
            // a deliberate deviation (design §2, D-map-control). A hosted bot's is a typed command, read into the record
            // the custom client's packet makes: a deliberate deviation (design §2, D-hosted-engine).
            in = (f.hosted() ? fastrsc.server.protocol.HostedDecoder.INSTANCE
                    : fastrsc.server.protocol.Codecs.decoder(f.map() ? fastrsc.server.protocol.ClientProfile.Family.CUSTOM
                            : p.profile.family())).decode(f, context);
        } catch (MalformedPacket e) {
            inbound(p, f, fastrsc.server.ops.InboundLog.WITHHELD | fastrsc.server.ops.InboundLog.MALFORMED | duel);
            throw e;
        } catch (RuntimeException e) {
            inbound(p, f, fastrsc.server.ops.InboundLog.WITHHELD | fastrsc.server.ops.InboundLog.MALFORMED | duel);
            throw new MalformedPacket("packet " + f.opcode() + " (" + f.payload().length + " B): " + e);
        } finally {
            context.p = null;
        }
        if (in == null || f.map() && !fastrsc.server.protocol.Codecs.sends(p.profile.family(), in.op())) {
            // A map control's command of an op the session's own client never sends is dropped:
            // a deliberate deviation (design §2, D-map-control).
            inbound(p, f, fastrsc.server.ops.InboundLog.WITHHELD | fastrsc.server.ops.InboundLog.IGNORED | duel);
            return;
        }
        // What a player keeps secret is withheld: a password, recovery answers or details, a bank PIN. A packet the parser
        // refused or took as nothing is withheld too, as what it carries is not known.
        boolean secret = in instanceof Inbound.SecuritySettings || in instanceof Inbound.Options o && o.pin() != null;
        inbound(p, f, (secret ? fastrsc.server.ops.InboundLog.WITHHELD : 0) | duel);
        if (!in.op().keepsMenu()) {
            cancelMenuHandler(p);
        }
        world.audit.scope = in.op();
        try {
            handle(p, in);
        } catch (UnsupportedOperationException e) {
            throw e;
        } catch (RuntimeException | Error e) {
            // PayloadProcessorManager.processed catches what the handler throws and answers false, so the player is asked to
            // leave once any fight ends, "Malformed packet!", and the packets behind it are handled; an Error too, which
            // Method.invoke hands over as an InvocationTargetException (PayloadProcessorManager.java:165-168,
            // Player.java:2515-2525). The line is logged, a deliberate deviation (design §2, U106).
            world.log("Unable to process incoming packets for player with username: " + p.username + ": " + e + " at "
                    + java.util.Arrays.stream(e.getStackTrace()).limit(6).map(String::valueOf)
                            .collect(java.util.stream.Collectors.joining(" < ")));
            p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, fastrsc.server.persist.LoginHistory.End.ERROR, "malformed packet");
        } finally {
            world.audit.scope = null;
        }
    }

    /**
     * What the relabel replay found its seats could not send, one line each: the tick, the player, the custom client's
     * opcode and why. The host reads and clears it ({@code GameServer.engineRelabelMisses}).
     */
    public final java.util.List<String> relabelMisses = new java.util.ArrayList<>();

    /**
     * A recorded custom client's packet on a hosted seat (the relabel replay, {@link Frame#relabel}), as the parse state now
     * reads it: the command that reads into the same record ({@code HostedEncoder}), as the seat's engine would send it. A
     * packet no command reads into (one the custom parser refuses or reads as nothing, an op or a field no command has) is
     * a miss: it is handled as the custom client's packet, so the replay goes on as recorded.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    private Frame relabelled(Player p, Frame f) {
        Frame custom = new Frame(f.opcode(), f.payload(), f.wireBytes(), f.joined(), f.length(), null, false, false);
        String why;
        context.p = p;
        try {
            Inbound in = fastrsc.server.protocol.Codecs.decoder(fastrsc.server.protocol.ClientProfile.Family.CUSTOM).decode(custom, context);
            byte[] command = in == null ? null : fastrsc.server.protocol.HostedEncoder.command(in, context);
            if (command != null) {
                byte[] fields = java.util.Arrays.copyOfRange(command, 1, command.length);
                return new Frame(command[0] & 0xFF, fields, command.length, f.joined(), fields.length, null, false, true);
            }
            why = in == null ? "reads as nothing" : "no command reads into " + in;
        } catch (RuntimeException e) {
            why = "the custom parser refuses it: " + e.getMessage();
        } finally {
            context.p = null;
        }
        relabelMisses.add(world.tick() + " " + p.username + " " + f.opcode() + " " + why);
        return custom;
    }

    /** {@code f} into the world's inbound log, where it keeps one. */
    private void inbound(Player p, Frame f, int flags) {
        if (world.inbound != null) {
            world.inbound.packet(world.tick(), world.wallTime(), p.index, p.databaseId, f.opcode(), flags, f.payload(), f.length());
        }
    }

    /** A parsed packet to its handler, as {@code PayloadProcessorManager} binds them (PayloadProcessorManager.java:22-134). */
    public void handle(Player p, Inbound in) {
        switch (in) {
            case Inbound.NoPayload n -> {
                switch (n.op()) {
                    // HEARTBEAT: the packet only refreshes the client activity time, as any packet queued does.
                    case HEARTBEAT -> {}
                    case LOGOUT -> logoutRequest(p);
                    case CONFIRM_LOGOUT -> confirmLogout(p);
                    case SKIP_TUTORIAL -> newPlayer.skipTutorial(p);
                    case ON_BLACK_HOLE -> blackHole(p);
                    default -> throw new IllegalStateException("no parser makes a NoPayload of " + n.op());
                }
            }
            case Inbound.MenuOption m -> menuReply(p, m.option());
            case Inbound.Bank b -> bank.handle(p, b);
            case Inbound.Shop s -> shops.handle(p, s);
            case Inbound.Options o -> interfaceOption(p, o);
            case Inbound.Walk w -> walk(p, w);
            case Inbound.PrivacySettings s -> privacy(p, s);
            case Inbound.Command c -> commands.handle(p, c.command());
            case Inbound.Prayer pr -> Prayers.handle(world, p, pr.op() == Inbound.Op.PRAYER_ACTIVATED, pr.prayerID());
            case Inbound.GameSetting g -> gameSetting(p, g);
            case Inbound.PlayerAppearance a -> newPlayer.appearance(p, a);
            case Inbound.CombatStyle c -> {
                // CombatStyleHandler: 0 controlled to 3 defensive; Player.setCombatStyle sends it back.
                if (c.style() >= 0 && c.style() <= 3) {
                    p.combatStyle = c.style();
                    p.send(new fastrsc.server.protocol.Outbound.CombatStyle(p.combatStyle));
                }
            }
            case Inbound.Chat c -> chat.handle(p, Chat.clientLine(c.message()));
            case Inbound.ItemCommand c -> {
                if (c.op() == Inbound.Op.ITEM_COMMAND) {
                    itemActions.command(p, c);
                } else {
                    itemActions.drop(p, c);
                }
            }
            case Inbound.Sleep s -> world.sleep.sleepWord(p, s.sleepWord());
            case Inbound.Friend fr -> {
                if (fr.op() == Inbound.Op.SOCIAL_SEND_PRIVATE_MESSAGE) {
                    globalChat.privateMessage(p, fr.player(), Chat.clientLine(fr.message()));
                } else {
                    friends.handle(p, fr.op(), fr.player());
                }
            }
            case Inbound.Equip e -> {
                switch (e.op()) {
                    case ITEM_EQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_BANK -> equip.equip(p, e);
                    default -> equip.unequip(p, e);
                }
            }
            case Inbound.PlayerTrade t -> trades.handle(p, t);
            case Inbound.PlayerDuel d -> duels.handle(p, d);
            case Inbound.SecuritySettings s -> security(p, s);
            case Inbound.TargetPosition t -> {
                if (t.op() == Inbound.Op.GROUND_ITEM_TAKE) {
                    interactions.take(p, t.coordinate().x(), t.coordinate().y(), t.itemId());
                } else if (t.op() == Inbound.Op.BLINK) {
                    blink(p, t.coordinate().x(), t.coordinate().y());
                } else {
                    throw new IllegalStateException("no parser makes a TargetPosition of " + t.op());
                }
            }
            case Inbound.TargetMob t -> interactions.handle(p, t);
            case Inbound.TargetObject t -> interactions.handle(p, t);
            case Inbound.Spell s -> interactions.handle(p, s);
            case Inbound.ItemOnMob u -> interactions.handle(p, u);
            case Inbound.ItemOnObject u -> interactions.handle(p, u);
            case Inbound.ItemOnGroundItem u -> interactions.handle(p, u);
            case Inbound.ItemOnItem u -> itemUse.onItem(p, u.slotIndex1(), u.slotIndex2());
            case Inbound.Report r -> report(p, r);
            // ClientDebugHandler logs the line at debug and answers nothing (ClientDebugHandler.java:17-20).
            case Inbound.DebugInfo d -> {}
            case Inbound.KnownPlayers k -> knownPlayers(p, k);
        }
    }

    /**
     * {@code KnownPlayersHandler.process} (KnownPlayersHandler.java:10-16): each entry's server index, which the known-player
     * bit tests (Player.java:4096-4103), into an array of 500 (Player.java:158), and no more than it holds. Two
     * deliberate deviations (design §2, U55, U86): the entry's server index is the one tested, and a list of more than
     * 500 is read no further than the array holds.
     */
    static void knownPlayers(Player p, Inbound.KnownPlayers k) {
        if (p.knownPlayerPids == null) {
            p.knownPlayerPids = new int[500];
        }
        p.knownPlayersCount = Math.min(k.playerCount(), p.knownPlayerPids.length);
        for (int i = 0; i < p.knownPlayersCount; i++) {
            p.knownPlayerPids[i] = k.playerServerIndex()[i];
        }
    }

    /**
     * {@code BlinkHandler.process} (BlinkHandler.java:11-21): a moderator teleports to the tile, with no bubble, and ends
     * a possession; anyone else is only marked suspicious.
     */
    private void blink(Player p, int x, int y) {
        if (p.isMod()) {
            walking.teleport(p, x, y, false);
            if (p.possessing != null) {
                actions.following.reset(p);
            }
        } else {
            world.log("player " + p.username + " suspicious for non mod player tried to blink");
        }
    }

    /** {@code ItemId.DISK_OF_RETURNING}. */
    private static final int DISK_OF_RETURNING = 387;

    /**
     * {@code BlackHoleHandler} (BlackHoleHandler.java:15-34): on the black hole, a player not busy goes back to the dwarven
     * mines, a disk of returning carried is used up, and the client told it is off the hole; a busy one in a fight is told
     * it cannot.
     */
    private void blackHole(Player p) {
        // Point.onBlackHole (Point.java:252-254).
        if (!p.inBounds(303, 3298, 307, 3302)) {
            return;
        }
        if (p.busy) {
            if (p.inCombat()) {
                Items.message(p, "You cannot do that whilst fighting!");
            }
            return;
        }
        walking.teleport(p, 311, 3348, false);
        Items.message(p, "you return to the dwarven mines");
        if (hasUnnoted(p, DISK_OF_RETURNING)) {
            var _ = items.carriedRemove(p, DISK_OF_RETURNING, 1, false, true);
            Items.message(p, "consuming your disk of returning");
        }
        p.sendOnBlackHole(p.inBounds(303, 3298, 307, 3302));
    }

    /** {@code CarriedItems.hasCatalogID(id, Optional.of(false))}: an unnoted one in the inventory, or worn on a tab world. */
    private boolean hasUnnoted(Player p, int id) {
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (i.id == id && !i.noted) {
                return true;
            }
        }
        return world.config.custom().wantEquipmentTab() && Items.equipmentSlotOf(p, id) != -1;
    }

    /** The report reasons that need no recent line of the reported player: botting, bug abuse, impersonation and the rest. */
    private static boolean needsNoRecentLine(int reason) {
        return reason == 4 || reason == 6 || reason == 8 + 64 || reason == 6 + 64 || reason == 4 + 32 || reason == 5 + 32
                || reason == 6 + 32 || reason == 7 + 32 || reason == 12 + 32;
    }

    /**
     * {@code ReportHandler} (ReportHandler.java:19-86; its minute between reports on the game clock, its lines' times on the wall clock): not oneself, a name given, a
     * recent line of the name for most reasons, a minute since the last report (a player mod may report at once), the name
     * an account here; then the thanks, the report's row for staff ({@code game_reports}), and a moderator's mute when the
     * report asks for one. The Discord post is not made.
     */
    private void report(Player p, Inbound.Report r) {
        String name = r.targetPlayerName();
        if (name.equalsIgnoreCase(p.username)) {
            Items.message(p, "You can't report yourself!!");
            return;
        }
        if (name.isEmpty()) {
            Items.message(p, "You must enter a name to report.");
            return;
        }
        if (!needsNoRecentLine(r.reason()) && !world.snapshots.spokeWithinAMinute(name, world.wallTime())) {
            Items.message(p, "For that rule you can only report players who have spoken or traded recently.");
            return;
        }
        // Player.canReport (Player.java:837-839).
        if (!p.isPlayerMod() && world.gameTime() - p.lastReport <= 60000) {
            Items.message(p, "You already sent an abuse report under 60 secs ago! Do not abuse this system!");
            return;
        }
        // GameDatabase.playerExists: MySqlQueries' userToId, a LIKE on the name (MySqlGameDatabase.java:117-127).
        if (world.staffIndex.like(name) == null) {
            Items.message(p, "Invalid player name.");
            return;
        }
        Items.message(p, "Thank-you, your abuse report has been received.");
        world.log(p.username + " reported " + name + " for reason " + r.reason());
        // GameReport.java:22-50, :53-68: the reported player's tile, -1 while offline, and its lines of the last minute.
        Player reported = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GAME_REPORTS, p, reported, p.username, name, r.reason(),
                world.snapshots.chatlog(name, world.wallTime(), java.time.ZoneId.systemDefault()), p.x, p.y, reported == null ? -1 : reported.x,
                reported == null ? -1 : reported.y, r.suggestsOrMutes() != 0, p.isMod());
        p.lastReport = world.gameTime();
        if (r.suggestsOrMutes() != 0 && p.isMod()) {
            // ReportHandler.muteCommand (ReportHandler.java:88-101): the command's own parse, then its plugins.
            commands.handle(p, "mute " + name + " -1");
        }
    }

    /**
     * Whether the player may ask for a security change of the kind, a password's ({@code CHANGE_PASS}) or recovery
     * questions' ({@code SET_RECOVERY}): none of that kind of its own still waiting, and {@code security_change_interval_seconds}
     * since its last of the kind asked for, whatever came of it. A deliberate deviation (design §2, D-change-password-rate).
     */
    private boolean securityChangeAllowed(Player p, Inbound.Op kind) {
        if (p.attributes.get(kind.name()) instanceof fastrsc.server.login.GenericRequest r && !r.processed()) {
            return false;
        }
        return !(p.attributes.get(kind.name() + "_at") instanceof Long at) || world.gameTime() - at >= securityChangeMillis;
    }

    /**
     * Whether the player may change its game password in game: never on a fastrsc link, whose login a token opened and
     * no game password, and on no connection under {@code password_changes} off. Upstream has no such switch; a change
     * refused is answered as upstream answers a change it does not queue, an authentic client's whose blocks failed: the
     * request logged and the IP's login attempt counted, then nothing queued and nothing sent
     * (SecuritySettingsHandler.java:29-37). A deliberate deviation (design §2, D-password-changes).
     */
    private boolean passwordChangeOpen(Player p) {
        return passwordChanges && !p.linked;
    }

    /** A security change of the kind asked for, refused when {@link #securityChangeAllowed} says so; whether it was not. */
    private boolean securityChangeAsked(Player p, Inbound.Op kind) {
        if (!securityChangeAllowed(p, kind)) {
            Items.message(p, "No changes made, you have made too many attempts. Please try again later.");
            return false;
        }
        p.attributes.put(kind.name() + "_at", world.gameTime());
        return true;
    }

    /**
     * Whether a screen's test of the kind (CHANGE_RECOVERY_REQUEST, CANCEL_RECOVERY_REQUEST, CHANGE_DETAILS_REQUEST) runs:
     * none of the kind within {@code security_change_interval_seconds}; refused, nothing is sent, as nothing is for a screen
     * asked for too soon after the login. A deliberate deviation (design §2, D-security-screen-rate).
     */
    private boolean screenAsked(Player p, Inbound.Op kind) {
        if (p.attributes.get(kind.name() + "_at") instanceof Long at && world.gameTime() - at < securityChangeMillis) {
            return false;
        }
        p.attributes.put(kind.name() + "_at", world.gameTime());
        return true;
    }

    /** {@code SecuritySettingsHandler.process} (SecuritySettingsHandler.java:26-118). */
    private void security(Player p, Inbound.SecuritySettings s) {
        switch (s.op()) {
            case CHANGE_PASS -> {
                // SecuritySettingsHandler.java:28-42: the IP's login attempt counted though its answer is not read, then
                // the request, which an authentic client's blocks may have failed (a custom client's never do).
                world.log("Change password request from: " + p.loginIp);
                world.security.loginAttempt(p.loginIp);
                if (!passwordChangeOpen(p)) {
                    world.log(p.loginIp + " - Pass change refused: " + (p.linked ? "a fastrsc link changes no game password"
                            : "password_changes is off"));
                    return;
                }
                if (!securityChangeAsked(p, Inbound.Op.CHANGE_PASS)) {
                    return;
                }
                if (s.passwords() != null) {
                    p.attributes.put(Inbound.Op.CHANGE_PASS.name(), world.security.changePassword(p, s.passwords()[0], s.passwords()[1]));
                }
            }
            case CANCEL_RECOVERY_REQUEST -> {
                if (screenAsked(p, s.op())) {
                    world.security.cancelRecoveryChange(p);
                }
            }
            case CHANGE_RECOVERY_REQUEST -> changeRecoveryRequest(p);
            case CHANGE_DETAILS_REQUEST -> changeDetailsRequest(p);
            case SET_RECOVERY -> setRecovery(p, s);
            case SET_DETAILS -> setDetails(p, s);
            default -> throw new IllegalArgumentException("not a security settings op: " + s.op());
        }
    }

    /**
     * {@code InterfaceOptionHandler} (handlers/InterfaceOptionHandler.java:36-98) for the bank's certificate and note
     * toggles, the bank and inventory swaps, the batch cancel, the iron man and PIN screens, the auction house, clans,
     * parties and OpenPK's points, as {@code PayloadCustomParser} reads them (PayloadCustomParser.java:875-1022).
     */
    private void interfaceOption(Player p, Inbound.Options o) {
        int option = o.index();
        int value = o.value();
        int value2 = o.value2();
        int slot = o.slot();
        int to = o.to();
        String pin = o.pin();
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        switch (option) {
            case 0 -> {
                if (world.config.bank().wantCertDeposit()) {
                    p.attributes.put("swap_cert", value == 1);
                }
            }
            case 1 -> {
                if (world.config.bank().wantBankNotes()) {
                    p.attributes.put("swap_note", value == 1);
                }
            }
            case 2, 3, 4, 5 -> {
                if (world.config.bank().wantCustomBanks()) {
                    switch (option) {
                        case 2 -> items.bankSwap(p, slot, to);
                        case 3 -> items.bankInsert(p, slot, to);
                        case 4 -> items.inventorySwap(p, slot, to);
                        default -> items.inventoryInsert(p, slot, to);
                    }
                }
            }
            case 7 -> {
                if (world.config.custom().spawnIronManNpcs()) {
                    ironManMode(p, value, value2);
                }
            }
            case 8 -> {
                // handleBankPinEntry (InterfaceOptionHandler.java:247-257): the PIN, or a cancel, for the bank PIN plugin to read.
                if (world.config.bank().wantBankPins() || world.config.bank().tolerateBankPins()) {
                    if (value == 0 && pin.length() == 4) {
                        p.attributes.put("bank_pin_entered", pin);
                    } else if (value == 1) {
                        p.attributes.put("bank_pin_entered", "cancel");
                    }
                }
            }
            case 6 -> {
                if (world.config.custom().batchProgression()) {
                    actions.interruptPlugins.accept(p);
                }
            }
            case 10 -> {
                if (world.config.custom().spawnAuctionNpcs()) {
                    auction(p, value, o.id(), o.amount(), o.price());
                }
            }
            case 11 -> {
                if (world.config.custom().wantClans()) {
                    clans.handle(p, o);
                }
            }
            case 12 -> {
                if (world.config.party().wantParties()) {
                    parties.handle(p, o);
                }
            }
            case 13 -> {
                if (world.config.custom().wantOpenpkPoints()) {
                    points.handle(p, value, o.amount());
                }
            }
            default -> {}
        }
    }

    /** {@code NpcId.IRONMAN} to {@code HARDCORE_IRONMAN}. */
    private static final int IRONMAN = 799;
    private static final int HARDCORE_IRONMAN = 801;

    /**
     * {@code handleIronmanMode} (InterfaceOptionHandler.java:135-245): on tutorial island a mode is set outright; off it a
     * player may only drop the mode, or turn a dropped one back to a regular iron man, by talking to a free Iron Man in
     * view; the deactivation setting changes only on the island, the bank PIN choice through an Iron Man as well.
     */
    private void ironManMode(Player p, int value, int value2) {
        boolean tutorial = p.inBounds(190, 720, 240, 770);
        if (value == 0) {
            int mode = value2;
            if (mode < 0 || mode > 3) {
                world.log("player " + p.username + " suspicious for trying to set invalid ironman mode: " + mode);
                return;
            }
            int current = p.ironMan;
            if (mode == current) {
                return;
            }
            if (tutorial) {
                p.ironMan = mode;
                p.send(new fastrsc.server.protocol.Outbound.IronMan(2, 0, p.ironMan, p.ironManRestriction));
                return;
            }
            switch (mode) {
                case 0, 1 -> {
                    if (mode == 1 && current <= 0 || current > 4) {
                        Items.message(p, "You cannot become an Ironman after leaving Tutorial Island.");
                        return;
                    }
                    if (p.ironManRestriction != 0) {
                        Items.message(p, "Your Ironman status is permanent and cannot be changed.");
                        return;
                    }
                    fastrsc.server.model.Npc ironMan = freeIronMan(p);
                    p.send(new fastrsc.server.protocol.Outbound.IronMan(2, 2, 0, 0));
                    if (ironMan == null) {
                        Items.message(p, "The Iron Men are currently busy. Please try again.");
                        return;
                    }
                    p.attributes.put("ironman_delete", true);
                    p.attributes.put("ironman_mode_new", mode);
                    initializeTalkScript(ironMan, p);
                }
                case 2 -> Items.message(p, "You cannot become an Ultimate Ironman after leaving Tutorial Island.");
                default -> Items.message(p, "You cannot become a Hardcore Ironman after leaving Tutorial Island.");
            }
        } else if (value == 1) {
            int setting = value2;
            if (setting < 0 || setting > 1) {
                world.log("player " + p.username + " suspicious for trying to set invalid ironman deactivation setting: " + setting);
                return;
            }
            if (!tutorial) {
                Items.message(p, "You cannot change this setting after leaving Tutorial Island.");
                return;
            }
            if (p.ironMan == 0) {
                Items.message(p, "Select an Ironman mode before changing this setting.");
                return;
            }
            if (setting == 0) {
                if (p.cache.containsKey("bank_pin")) {
                    p.ironManRestriction = 0;
                    p.send(new fastrsc.server.protocol.Outbound.IronMan(2, 0, p.ironMan, p.ironManRestriction));
                    return;
                }
                fastrsc.server.model.Npc ironMan = freeIronMan(p);
                p.send(new fastrsc.server.protocol.Outbound.IronMan(2, 2, 0, 0));
                if (ironMan == null) {
                    Items.message(p, "The Iron Men are currently busy. Please try again.");
                    return;
                }
                p.attributes.put("ironman_pin", true);
                initializeTalkScript(ironMan, p);
            } else {
                p.ironManRestriction = 1;
                p.send(new fastrsc.server.protocol.Outbound.IronMan(2, 0, p.ironMan, p.ironManRestriction));
            }
        }
    }

    /** The first Iron Man in the player's view that is not busy ({@code getNpcsInView}, RegionManager.java:68-78). */
    private fastrsc.server.model.Npc freeIronMan(Player p) {
        for (fastrsc.server.model.Npc n : entry.view().npcsInView(p)) {
            if (n.id >= IRONMAN && n.id <= HARDCORE_IRONMAN && !n.busy) {
                return n;
            }
        }
        return null;
    }

    /**
     * {@code Npc.initializeTalkScript} (Npc.java:791-803): an "Init Talk Script" event with no owner that sets the talk's
     * interaction and hands {@code TalkNpc} to the plugins.
     */
    private void initializeTalkScript(fastrsc.server.model.Npc n, Player p) {
        world.events.add(new fastrsc.server.event.WorldEvent("Init Talk Script", 0, () -> {
            fastrsc.server.action.Actions.setInteractions(n, p, fastrsc.server.model.Npc.Interaction.NPC_TALK_TO);
            n.multiTimeout = -1;
            n.playerWantsNpc = false;
            interactions.triggers().handle(fastrsc.server.action.Triggers.Trigger.TALK_NPC, p, n);
        }));
    }

    /** {@code IronmanMode}: an ironman, ultimate, hardcore or transfer account (IronmanMode.java, Player.java:544-555). */
    private static boolean anyIronMan(Player p) {
        return p.ironMan >= 1 && p.ironMan <= 4;
    }

    /**
     * {@code handleAuction} (InterfaceOptionHandler.java:259-354, reference on game time): the iron men refused,
     * nothing unless an auctioneer opened the screen, the 100 total levels, then the action; the exchange
     * time is stamped after any action, refused or not. The three-second waits are unscaled game ms.
     */
    private void auction(Player p, int action, int id, int amount, int price) {
        if (anyIronMan(p)) {
            Items.message(p, "As an Ironman, you cannot use the Auction.");
            return;
        }
        // While a countdown has time left; once it has run out the house opens again (InterfaceOptionHandler.java:266-269).
        if (world.countdown.timeUntilShutdown() > 0) {
            Items.message(p, "Auction house is disabled until server restart!");
            return;
        }
        if (!(p.attributes.get("auctionhouse") instanceof Boolean open && open)) {
            return;
        }
        if (p.totalLevel() < 100) {
            p.send(new fastrsc.server.protocol.Outbound.Box(false, "You must have 100 total skill before using the auction house."));
            return;
        }
        // A buy, a sale or a cancel in a trade or a duel is refused, a deliberate deviation (design §2, U170).
        if (action >= 0 && action <= 2 && fastrsc.server.market.Market.trading(p)) {
            return;
        }
        fastrsc.server.market.Market market = world.market;
        long now = world.gameTime();
        switch (action) {
            case 0 -> {
                if (now - p.lastExchangeTime < 3000) {
                    p.send(new fastrsc.server.protocol.Outbound.Box(false,
                            "@ora@[Auction House - Warning] % @whi@ You are acting too quickly, please wait 3 seconds."));
                } else {
                    market.addBuyAuctionItemTask(p, id, amount);
                }
            }
            case 1 -> {
                if (now - p.lastExchangeTime < 3000) {
                    p.send(new fastrsc.server.protocol.Outbound.Box(false,
                            "@ora@[Auction House - Warning]@whi@ You are acting too quickly, please wait 3 seconds."));
                } else {
                    market.addNewAuctionItemTask(p, id, amount, price);
                }
            }
            case 2 -> {
                if (now - p.lastExchangeTime < 3000) {
                    p.send(new fastrsc.server.protocol.Outbound.Box(false,
                            "@ora@[Auction House - Warning]@whi@ You are acting too quickly, please wait 3 seconds."));
                } else {
                    market.addCancelAuctionItemTask(p, id);
                }
            }
            case 3 -> {
                long last = p.attributes.get("ah_refresh") instanceof Long l ? l : now - 5000;
                if (now - last < 5000) {
                    p.send(new fastrsc.server.protocol.Outbound.Box(false,
                            "@ora@[Auction House - Warning]@whi@ You are acting too quickly, please wait 5 seconds."));
                } else {
                    p.attributes.put("ah_refresh", now);
                    Items.message(p, "@gre@[Auction House]@whi@ List has been refreshed!");
                    market.addRequestOpenAuctionHouseTask(p);
                }
            }
            case 4 -> p.attributes.put("auctionhouse", false);
            default -> market.addModeratorDeleteItemTask(p, id);
        }
        p.lastExchangeTime = now;
    }

    /**
     * {@code Player.cancelMenuHandler} (Player.java:2671-2677), before the packet's handler: the menu is
     * dropped with no close sent, and the player is no longer busy unless it owns a script besides the menu's
     * ({@code GameWorld.free}, D-menu-cancel-keeps-busy).
     */
    private void cancelMenuHandler(Player p) {
        if (p.menuHandler != null) {
            p.canceledMenuHandler = true;
            p.option = -1;
            p.menuHandler = null;
            world.free(p, 1);
        }
    }

    /**
     * {@code MenuReplyHandler} (handlers/MenuReplyHandler.java:11-30): the menu closed (a 252) and the
     * reply recorded, which the plugin's poll reads in its event pass. Option 30 answers with no text.
     */
    private void menuReply(Player p, int option) {
        fastrsc.server.model.player.MenuHandler menu = p.menuHandler;
        if (menu == null) {
            return;
        }
        if (option == -1) {
            menu.handleReply(option, null);
            return;
        }
        String reply = option == 30 ? "" : menu.getOption(option);
        // Player.resetMenuHandler (Player.java:2659-2669).
        p.option = -1;
        p.menuHandler = null;
        p.send(new fastrsc.server.protocol.Outbound.Built(252, new byte[0]));
        if (reply == null) {
            world.log("menu reply with null reply from " + p.username);
        } else {
            menu.handleReply(option, reply);
        }
    }

    /**
     * {@code LogoutRequest} (handlers/LogoutRequest.java:12-23): an unregister request, decided at the logout phase;
     * refused while the player cannot log out, a staff member denying logouts told how to stop. Also a logout its own user
     * asked for elsewhere, before its connection is closed ({@code GameServer#logOutThenClose}).
     */
    public void logoutRequest(Player p) {
        if (!p.canLogout(world)) {
            p.send(new fastrsc.server.protocol.Outbound.CantLogout());
            if (p.denyAllLogoutRequests) {
                Items.questMessage(p, "Type @or2@::stayin@whi@ if you would actually like to log out.");
            }
            return;
        }
        p.unregister(Player.Force.FAIL_IN_COMBAT, fastrsc.server.persist.LoginHistory.End.LOGOUT, null);
    }

    /**
     * {@code Logout} (handlers/Logout.java:12-21), which 38 and 69 send for a logout, their maps having no request: an
     * unregister request when the player can log out, else a staff member denying logouts told how to stop. The
     * logout plugins it runs first do nothing (PlayerLogout.java:8-10, Default.java:304-306).
     */
    private void confirmLogout(Player p) {
        if (p.canLogout(world)) {
            p.unregister(Player.Force.FAIL_IN_COMBAT, fastrsc.server.persist.LoginHistory.End.LOGOUT, null);
        } else if (p.denyAllLogoutRequests) {
            Items.questMessage(p, "Type @or2@::stayin@whi@ if you would actually like to log out.");
        }
    }

    /**
     * {@code GameSettingHandler} (handlers/GameSettingHandler.java): from index 4 a cache setting and
     * nothing sent; below it one of the three game settings, then all the settings sent. A custom client
     * past 235 sets the index itself, and 3, past the three, is refused as one past 99 is (:15-18);
     * a deliberate deviation (design §2, U104).
     */
    private void gameSetting(Player p, Inbound.GameSetting g) {
        int idx = g.index();
        int value = g.value();
        if (idx < 0 || idx > 99) {
            return;
        }
        if (idx >= 4) {
            if (idx < SETTING_KEYS.length && SETTING_KEYS[idx] != null) {
                p.cache.put(SETTING_KEYS[idx], SETTING_INT[idx] ? (Object) value : (Object) (value == 1));
            }
            return;
        }
        if (p.profile.authenticGameSettings()) {
            authenticGameSetting(p, g);
            p.send(entry.gameSettings(p));
            return;
        }
        if (idx >= p.gameSettings.length) {
            return;
        }
        p.gameSettings[idx] = value == 1;
        p.send(entry.gameSettings(p));
    }

    /**
     * An authentic client's index (GameSettingHandler.java:101-114): 0 the camera, 2 the mouse buttons, 3 the sound,
     * each the value the parser put in its field; 1 a PK mode change, which spends one of the changes left. The 115, 69
     * and 38 parsers leave the sound field 0 (Payload115Parser.java:512-522, Payload69Parser.java:469-481), so from those
     * clients setting 3 stores the sound off.
     */
    private void authenticGameSetting(Player p, Inbound.GameSetting g) {
        switch (g.index()) {
            case 0 -> p.gameSettings[0] = g.cameraModeAuto() == 1;
            case 2 -> p.gameSettings[1] = g.mouseButtonOne() == 1;
            case 3 -> p.gameSettings[2] = g.soundDisabled() == 1;
            case 1 -> {
                // getPkChanges (Player.java:566-579): none left without PK mode and no count kept, so nothing changes.
                if (world.config.retro().usesPkMode() || p.cache.containsKey("pk_changes_left")) {
                    throw new UnsupportedOperationException("PK mode is not modelled");
                }
            }
            default -> {}
        }
    }

    /**
     * {@code WalkRequest} (handlers/WalkRequest.java). Busy with no menu open (the packet has cancelled
     * any), the walk is refused, and with batch progression the player's plugins are marked interrupted
     * (WalkRequest.java:24-29). In a fight only a walk to a point may retreat; a walk to an entity, which the client
     * sends before each click on an NPC, a player, an object or a ground item, is dropped untold (:31-32, :90-92).
     */
    private void walk(Player p, Inbound.Walk w) {
        if (p.busy && p.menuHandler == null) {
            if (world.config.custom().batchProgression()) {
                actions.interruptPlugins.accept(p);
            }
            return;
        }
        boolean toPoint = w.op() == Inbound.Op.WALK_TO_POINT;
        if (p.inCombat() && (!toPoint || !retreat(p))) {
            return;
        }
        actions.resetAll(p);
        actions.resetPath(p);
        int n = w.steps().size();
        int[] dx = new int[n];
        int[] dy = new int[n];
        for (int i = 0; i < n; i++) {
            dx[i] = w.steps().get(i).x();
            dy[i] = w.steps().get(i).y();
        }
        walking.walkTo(p, w.firstStep().x(), w.firstStep().y(), dx, dy, toPoint);
    }

    /**
     * {@code WalkRequest}'s retreat (WalkRequest.java:31-93): allowed once the opponent has swung three
     * times, the fight then ended for both sides; refused before that.
     */
    private boolean retreat(Player p) {
        fastrsc.server.model.Mob opponent = p.opponent;
        if (opponent == null) {
            return false;
        }
        if (opponent.hitsMade < 3) {
            Items.message(p, "You can't retreat during the first 3 rounds of combat");
            return false;
        }
        // The duel's "projectile" attribute it would cancel is never set (Player.java:2215-2217).
        if (p.duel.active && p.duel.options[fastrsc.server.model.player.Duel.NO_RETREAT]) {
            Items.message(p, "You cannot retreat from this duel!");
            return false;
        }
        opponent.lastOpponent = opponent.opponent;
        p.lastOpponent = p.opponent;
        p.combatTimer = world.gameTime();
        if (p.opponent instanceof Player victim) {
            Items.message(victim, "Your opponent is retreating!");
            sound(victim, "retreat");
            // The one left behind is immune to players' attacks for a while too.
            victim.ranAwayTimer = world.tick();
        }
        p.combatState = fastrsc.server.model.Mob.CombatState.RUNNING;
        if (opponent instanceof Player op) {
            // Both sides of a PvP fight are kept from NPCs' attacks when one retreats.
            op.combatState = fastrsc.server.model.Mob.CombatState.RUNNING;
            if (op.inCombat()) {
                combat.resetCombatEvent(op);
            }
            op.ranAwayTimer = world.tick();
        } else {
            opponent.combatState = fastrsc.server.model.Mob.CombatState.WAITING;
        }
        if (p.inCombat()) {
            combat.resetCombatEvent(p);
        }
        p.ranAwayTimer = world.tick();
        sound(p, "retreat");
        // WalkRequest.java:72-81.
        Parties.update(world, p);
        if (opponent instanceof Player op) {
            Parties.update(world, op);
        }
        if (opponent instanceof fastrsc.server.model.Npc) {
            interactions.triggers().handle(fastrsc.server.action.Triggers.Trigger.ESCAPE_NPC, p, opponent);
        }
        return true;
    }

    /** {@code ActionSender.sendSound}: members worlds only (ActionSender.java:1343-1352). */
    private void sound(Player p, String name) {
        if (world.config.game().memberWorld()) {
            p.send(new fastrsc.server.protocol.Outbound.PlaySound(name));
        }
    }

    /** {@code PrivacySettingHandler}: each setting through {@code PlayerSettings.setPrivacySetting} ({@code WorldEntry}). */
    private void privacy(Player p, Inbound.PrivacySettings s) {
        int[] next = {s.blockChat(), s.blockPrivate(), s.blockTrade(), s.blockDuel(), s.hideStatus()};
        for (int i = 0; i < next.length; i++) {
            entry.setPrivacySetting(p, i, next[i]);
        }
    }

    /**
     * {@code SecuritySettingsHandler}'s CHANGE_RECOVERY_REQUEST (SecuritySettingsHandler.java:61-74): nothing within two seconds
     * of the login, else the recovery screen (224) unless a change of recovery questions younger than fourteen days is
     * pending. A fastrsc link is sent no screen, as nothing is sent within those two seconds (:63-65), so its player sets
     * no recovery questions: a deliberate deviation (design §2, D-password-changes).
     */
    private void changeRecoveryRequest(Player p) {
        if (p.linked || world.gameTime() - p.currentLogin <= 2000 || !screenAsked(p, Inbound.Op.CHANGE_RECOVERY_REQUEST)) {
            return;
        }
        world.security.recoveryScreen(p, () -> {
            // ActionSender.sendRecoveryScreen (ActionSender.java:191-195).
            p.changingRecovery = true;
            p.send(new fastrsc.server.protocol.Outbound.Built(224, new byte[0]));
        });
    }

    /**
     * SET_RECOVERY (SecuritySettingsHandler.java:85-104): only after the recovery screen was sent; the questions and
     * answers as the parser gave them, which an authentic client's blocks may have failed (a custom client's never do).
     */
    private void setRecovery(Player p, Inbound.SecuritySettings s) {
        if (!p.changingRecovery) {
            world.log("player " + p.username + " suspicious for player recovery questions packet without changing recovery");
            return;
        }
        p.changingRecovery = false;
        world.log("Change recovery questions request from: " + p.loginIp);
        world.security.loginAttempt(p.loginIp);
        if (!securityChangeAsked(p, Inbound.Op.SET_RECOVERY)) {
            return;
        }
        if (s.questions() != null && s.answers() != null) {
            p.attributes.put(Inbound.Op.SET_RECOVERY.name(), world.security.changeRecovery(p, s.questions(), s.answers()));
        }
    }

    /** SET_DETAILS (SecuritySettingsHandler.java:105-118): only after the details screen was sent; none when one was cut. */
    private void setDetails(Player p, Inbound.SecuritySettings s) {
        if (!p.changingDetails) {
            world.log("player " + p.username + " suspicious for player contact details packet without change details");
            return;
        }
        p.changingDetails = false;
        world.log("Change contact details request from: " + p.loginIp);
        if (s.details() == null) {
            world.log(p.loginIp + " - Set contact details failed: error receiving correctly contact details");
            return;
        }
        world.security.setDetails(p, s.details());
    }

    /**
     * {@code SecuritySettingsHandler}'s CHANGE_DETAILS_REQUEST (SecuritySettingsHandler.java:75-84): the contact details
     * screen (232), unless details were set within a day. A fastrsc link is sent no screen, as the recovery screen is
     * not within two seconds of the login (:63-65), so its player sets no contact
     * details: a deliberate deviation (design §2, D-password-changes).
     */
    private void changeDetailsRequest(Player p) {
        if (p.linked || !screenAsked(p, Inbound.Op.CHANGE_DETAILS_REQUEST)) {
            return;
        }
        world.security.detailsScreen(p, () -> {
            // ActionSender.sendDetailsScreen (ActionSender.java:197-201).
            p.changingDetails = true;
            p.send(new fastrsc.server.protocol.Outbound.Built(232, new byte[0]));
        });
    }
}
