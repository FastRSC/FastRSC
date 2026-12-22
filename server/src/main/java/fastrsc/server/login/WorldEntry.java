package fastrsc.server.login;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.ItemDef;
import fastrsc.world.quests.Quest;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * {@code ActionSender.sendLogin} for a custom client (ActionSender.java:2066-2161), packet by packet in
 * upstream's order, and the player-state packets it and others send.
 */
public final class WorldEntry {

    /** {@code Quests.PEELING_THE_ONION}. */
    private static final int PEELING_THE_ONION = 51;

    private final GameWorld world;
    private final ServerConfig config;
    private final ViewUpdater view;

    private final SkillTable skills;
    /** The friend and ignore lists' packets, set by the server once its socials exist. */
    public fastrsc.server.player.Friends friends;

    public WorldEntry(GameWorld world, ViewUpdater view) {
        this.world = world;
        this.config = world.config;
        this.view = view;
        this.skills = SkillTable.of(config);
    }

    public ViewUpdater view() {
        return view;
    }

    public SkillTable skills() {
        return skills;
    }

    /** {@code Skills.getSkillName} (constants/Skills.java:266-268): the short name. */
    public String skillName(int skill) {
        return skills.shortNames().get(skill);
    }

    /** {@code ActionSender.sendWorldInfo} (ActionSender.java:1871-1879): the index, the plane geometry, the player's floor. */
    public void sendWorldInfo(Player p) {
        p.send(worldInfo(p));
    }

    /** {@link #sendWorldInfo}'s packet. */
    public Outbound.WorldInfo worldInfo(Player p) {
        return new Outbound.WorldInfo(p.index, 2304, 1776, p.y / 944, 944);
    }

    /**
     * The reads of {@link #send} that throw on what the character holds or on what the port refuses, made on the plain
     * data before its admission publishes it, so that {@code send} does not throw on them.
     */
    public void validate(Player p) {
        Object stored = p.cache.get(HIDE_ONLINE);
        if (stored instanceof String text) {
            stored = Integer.parseInt(text);
        }
        if (stored != null && !(stored instanceof Integer)) {
            throw new IllegalArgumentException("Object found, but not an Integer: " + HIDE_ONLINE);
        }
        if (p.lastLogin == 0L && config.retro().usesClasses()) {
            throw new UnsupportedOperationException("the player classes' first login is not modelled");
        }
        if (p.cache.containsKey("openpk_points")) {
            var _ = cacheLong(p, "openpk_points");
        }
        if (config.custom().wantExperienceElixirs()) {
            throw new fastrsc.server.Unreachable("want_experience_elixirs is refused at a live boot (UnsupportedSettings)");
        }
        var _ = quests(p);
        var _ = stats(p);
    }

    /** Everything after {@code registerPlayer}: the player is in the world list and its region. */
    public void send(Player p) {
        send(p, false);
    }

    /**
     * The login state, as {@link #send(Player)} sends it, to a bot channel's reattached player (docs/bot-transport.md
     * §3.10): a character's first login granted its starter items and opened its appearance screen once, so a reattach in
     * its first session reopens the screen only while it is still open, and a sleeping player stays asleep.
     * A deliberate deviation (design §2, D-bot-reattach).
     */
    public void sendReattached(Player p) {
        send(p, true);
    }

    private void send(Player p, boolean reattach) {
        loadHideOnline(p);
        sendPrivacySettings(p);
        // The welcome line, a QUEST message with no sender (ActionSender.java:2070).
        p.send(new Outbound.ServerMessage(0, 3, "Welcome to " + config.game().serverName() + "!"));
        // While a holiday drop runs, its notice (ActionSender.java:2072-2074).
        if (world.holidayDropOccurring.getAsBoolean()) {
            p.send(new Outbound.ServerMessage(0, 3, "@mag@There is a Holiday Drop Event going on now! Type @gre@::drop@mag@ for more information."));
        }
        p.send(gameSettings(p));
        sendWorldInfo(p);
        p.send(quests(p));
        p.sendOnTutorial(p.inBounds(190, 720, 240, 770) && world.showTutorialSkipOption.getAsBoolean());
        p.send(welcomeInfo(p));
        p.sendOnBlackHole(p.inBounds(303, 3298, 307, 3302));
        p.send(new Outbound.UnlockedAppearances(p.unlockedSkinColours));
        boolean tutorialLanding = p.inBounds(214, 739, 221, 747);
        if (reattach) {
            if (p.changingAppearance) {
                sendAppearanceScreen(p);
            }
        } else if (p.lastLogin == 0L) {
            p.cache.put("tutorial_appearance", false);
            sendAppearanceScreen(p);
            if (config.retro().usesClasses()) {
                throw new UnsupportedOperationException("the player classes' first login is not modelled");
            }
            if (config.custom().wantOpenpkPoints()) {
                for (Item i : OPENPK_STARTER_ITEMS) {
                    p.inventory.add(new Item(i.id, i.amount, i.noted, false));
                    world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, i.id, i.noted, i.amount);
                }
            } else {
                // Constants.STARTER_ITEMS (Constants.java:50): a bronze axe, a tinderbox, cooked meat.
                for (int id : STARTER_ITEMS) {
                    p.inventory.add(new Item(id, 1, false, false));
                    world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, id, false, 1);
                }
            }
            // Block PK chat by default.
            p.cache.put("setting_block_global", 3);
        }
        sendInventory(p);
        checkEquipment(p);
        p.send(stats(p));
        sendEquipmentStats(p);
        p.send(new Outbound.PrayersActive(p.prayers.clone()));
        p.send(new Outbound.Fatigue(p.fatigue));
        if (p.cache.containsKey("openpk_points") && cacheLong(p, "openpk_points") > 0) {
            // Player.setOpenPkPoints (Player.java:3079-3082).
            p.openPkPoints = cacheLong(p, "openpk_points");
            p.send(new Outbound.OpenPkPoints(p.openPkPoints));
        }
        view.startUpdates();
        // A hosted bot's view begins at the end of the tick it joins, as its engine's does, not part-way through it:
        // a deliberate deviation (design §2, D-hosted-engine).
        if (!p.hosted) {
            view.sendUpdatePackets(p);
        }
        // getElixir is 0 with no elixir running, so the timer goes out whenever the world has elixirs.
        if (config.custom().wantExperienceElixirs()) {
            throw new fastrsc.server.Unreachable("want_experience_elixirs is refused at a live boot (UnsupportedSettings)");
        }
        if (!reattach) {
            p.sleeping = false;
            p.send(new Outbound.StopSleep());
        }
        if (!p.changingAppearance && p.cache.containsKey("tutorial_appearance")) {
            sendAppearanceScreen(p);
        }
        if (tutorialLanding) {
            p.send(new Outbound.Box(true, "@gre@Welcome to the " + config.game().serverName()
                    + " tutorial.% %Most actions are performed with the mouse. To walk around left click on the ground where you"
                    + " want to walk. To interact with something, first move your mouse pointer over it. Then left click or right"
                    + " click to perform different actions% %Try left clicking on one of the guides to talk to her. She will tell"
                    + " you more about how to play"));
        }
        p.send(new Outbound.NpcKills(p.npcKills, -1, 0));
        p.send(new Outbound.CombatStyle(p.combatStyle));
        p.send(new Outbound.IronMan(2, 0, p.ironMan, p.ironManRestriction));
        if (config.custom().wantBankPresets()) {
            for (int i = 0; i < Player.BANK_PRESETS; i++) {
                p.send(bankPreset(p, i));
            }
        }
        if (!config.game().wantFatigue()) {
            p.send(new Outbound.ExperienceToggle(experienceFrozen(p)));
        }
        // Off the wilderness, the auction house's notice of what it holds for the player (ActionSender.java:2153-2157),
        // a task its next pass runs.
        if (config.custom().spawnAuctionNpcs() && !fastrsc.server.npc.NpcAi.inWilderness(p.x, p.y) && world.market != null) {
            world.market.addCollectableItemsNotificationTask(p);
        }
        friends.sendFriendList(p);
        friends.sendIgnoreList(p);
    }

    /**
     * {@code Constants.OPENPK_STARTER_ITEMS} (Constants.java:51): iron gear, a ruby amulet of strength, a hundred of each
     * elemental and mind rune, a shortbow and iron arrows, ten thousand noted lobsters and sharks.
     */
    private static final Item[] OPENPK_STARTER_ITEMS = {new Item(77, 1, false, false), new Item(316, 1, false, false),
        new Item(6, 1, false, false), new Item(8, 1, false, false), new Item(7, 1, false, false), new Item(9, 1, false, false),
        new Item(33, 100, false, false), new Item(35, 100, false, false), new Item(32, 100, false, false),
        new Item(34, 100, false, false), new Item(31, 100, false, false), new Item(189, 1, false, false),
        new Item(638, 100, false, false), new Item(373, 10000, true, false), new Item(546, 10000, true, false)};

    /** {@code Cache.getLong} (Cache.java:149-158): a missing key or one that is not a Long throws. */
    private static long cacheLong(Player p, String key) {
        if (!(p.cache.get(key) instanceof Long l)) {
            throw new IllegalArgumentException("Object found, but not a Long: " + key);
        }
        return l;
    }

    /** {@code Constants.STARTER_ITEMS}: {@code BRONZE_AXE}, {@code TINDERBOX}, {@code COOKEDMEAT}. */
    private static final int[] STARTER_ITEMS = {87, 166, 132};

    /**
     * {@code ActionSender.sendAppearanceScreen} (ActionSender.java:169-174): the screen open, the unlocked
     * skin colours worked out again and, the player being logged in, sent ({@code setUnlockedSkinColours},
     * Player.java:4268-4272), then the screen itself.
     */
    public void sendAppearanceScreen(Player p) {
        p.changingAppearance = true;
        p.unlockedSkinColours = unlockedSkinColours(p);
        if (p.loggedIn) {
            p.send(new Outbound.UnlockedAppearances(p.unlockedSkinColours));
        }
        p.send(new Outbound.Built(59, new byte[0]));
    }

    /** {@code Player.isExperienceFrozen}: the {@code freezexp} cache flag (Player.java:3729-3734). */
    private static boolean experienceFrozen(Player p) {
        return p.cacheBool("freezexp", false);
    }

    /** {@code sendQuestInfo(player, id, stage)} (ActionSender.java:1183-1198): the stage, and once complete the whole list. */
    public void sendQuestInfo(Player p, int id, int stage) {
        p.send(new Outbound.QuestUpdate(id, stage, stage < 0 ? quests(p) : null));
    }

    /** {@code sendQuestInfo} (ActionSender.java:1158-1178). */
    public Outbound.Quests quests(Player p) {
        List<Quest> qs = world.image.quests().quests();
        int n = qs.size();
        int[] ids = new int[n];
        int[] stages = new int[n];
        String[] names = new String[n];
        for (int i = 0; i < n; i++) {
            Quest q = qs.get(i);
            // The completed flags are an array as long as the list, indexed by quest id (:1172).
            if (q.id() >= n) {
                throw new ArrayIndexOutOfBoundsException("quest id " + q.id() + " past the list of " + n);
            }
            ids[i] = q.id();
            stages[i] = p.quests.getOrDefault(q.id(), 0);
            names[i] = q.name();
        }
        return new Outbound.Quests(ids, stages, names);
    }

    /**
     * {@code sendLoginBox} (ActionSender.java:1111-1123): the days since the last login and since a pending recovery
     * change, on wall time. With {@code account_recovery} off no change is kept, so the load gives none (0) and every
     * login is sent -1, a deliberate deviation (design §2, D-security-details-unkept).
     */
    private Outbound.WelcomeInfo welcomeInfo(Player p) {
        long now = world.wallTime();
        return new Outbound.WelcomeInfo(p.lastIp, (int) ((now / 1000 - p.lastLogin) / 86400), daysSinceRecoveryChange(now,
                p.lastRecoveryChangeRequest));
    }

    /**
     * {@code daysSinceRecoveryChange} as {@code sendLoginBox} works it out (ActionSender.java:1115-1117,
     * Player.java:1261-1264): the whole days since {@code changeSet}, or -1 when they are as many as the days since the
     * epoch, which a change never asked (0) gives.
     */
    static int daysSinceRecoveryChange(long nowMs, long changeSet) {
        int days = (int) ((nowMs / 1000 - changeSet) / 86400);
        long currently = nowMs / (1000 * 86400);
        return days - currently == 0 ? -1 : days;
    }

    /** {@code PlayerSettings.BLOCK_ALL_CACHES} (PlayerSettings.java:23-29). */
    private static final String[] BLOCK_ALL_CACHES = {
        "setting_block_all_chat", "setting_block_all_private", "setting_block_all_trade", "setting_block_all_duel",
        "setting_hide_all_status"
    };

    /**
     * {@code PlayerSettings.setPrivacySetting} (PlayerSettings.java:46-68): nothing for the value it has; else the value,
     * its block-all cache key, for private messages a friend update to every player who has this one as a friend, and for
     * the hide-status one the value in the cache unless it is 2.
     */
    public void setPrivacySetting(Player p, int i, int value) {
        if (!privacy(p, i, value)) {
            return;
        }
        // The four stored settings are the name's, in every realm (D-socials-every-realm).
        if (i < 4) {
            friends.privacyChanged(p, i, value);
        }
    }

    /**
     * Privacy setting {@code i} the name's session in another realm set, set here as {@link #setPrivacySetting} sets it
     * and sent to the client, which did not set it. A deliberate deviation (design §2, D-socials-every-realm).
     */
    public void twinPrivacy(Player p, int i, int value) {
        if (privacy(p, i, value)) {
            sendPrivacySettings(p);
        }
    }

    /** {@code setPrivacySetting}'s change; false for the value it has. */
    private boolean privacy(Player p, int i, int value) {
        if (p.privacy[i] == value) {
            return false;
        }
        p.privacy[i] = value;
        world.socialsChanged.accept(p.usernameHash);
        boolean blockAll = value == 2;
        if (!(p.cache.get(BLOCK_ALL_CACHES[i]) instanceof Boolean v) || v != blockAll) {
            p.cache.put(BLOCK_ALL_CACHES[i], blockAll);
        }
        if (i == 1) {
            friends.privateBlockChanged(p, p.index);
        } else if (i == 4 && !blockAll) {
            // Player.setHideOnline (Player.java:582-584). Only a 38 to 69 client's packet carries the byte
            // (Payload38Parser.java:485, Payload69Parser.java:485).
            p.cache.put(HIDE_ONLINE, value);
        }
        return true;
    }

    private static final String HIDE_ONLINE = "setting_hide_online";

    /**
     * The last line of {@code PlayerService.loadPlayer} (PlayerService.java:69), which runs once the cache is loaded: the
     * stored hide-status value set as a privacy setting. {@code Player.getHideOnline} (Player.java:586-588) reads it as
     * {@code Cache.getInt} does (Cache.java:76-88): a String is parsed, any other value that is not an Integer throws.
     */
    private void loadHideOnline(Player p) {
        Object stored = p.cache.get(HIDE_ONLINE);
        if (stored instanceof String text) {
            stored = Integer.parseInt(text);
        }
        if (stored != null && !(stored instanceof Integer)) {
            throw new IllegalArgumentException("Object found, but not an Integer: " + HIDE_ONLINE);
        }
        setPrivacySetting(p, 4, stored == null ? 0 : (byte) (int) (Integer) stored);
    }

    /** {@code sendPrivacySettings} (ActionSender.java:1277-1287): the settings as stored. */
    public void sendPrivacySettings(Player p) {
        p.send(privacySettings(p));
    }

    public Outbound.PrivacySettings privacySettings(Player p) {
        return new Outbound.PrivacySettings(p.privacy[0], p.privacy[1], p.privacy[2], p.privacy[3], p.privacy[4]);
    }

    /**
     * {@code sendGameSettings} (ActionSender.java:640-687): the three game settings, the custom client's options in its
     * order, and the PK mode and its changes left as {@code getPkMode} and {@code getPkChanges} read the cache
     * (Player.java:554-579). PK mode is not modelled (Packets.authenticGameSetting): with it on, the first read of the
     * changes stores 2, which is the value carried here without the store.
     */
    public Outbound.GameSettings gameSettings(Player p) {
        byte[] custom = customOptions(p, config.client(), config.custom());
        int pkChanges = p.cache.containsKey("pk_changes_left") ? p.cacheInt("pk_changes_left", 0)
                : config.retro().usesPkMode() ? 2 : 0;
        return new Outbound.GameSettings(p.gameSettings[0] ? 1 : 0, p.gameSettings[1] ? 1 : 0, p.gameSettings[2] ? 1 : 0, custom,
                p.cacheInt("pk_mode", 0), pkChanges);
    }

    private byte[] customOptions(Player p, ServerConfig.Client cl, ServerConfig.Custom cu) {
        Outbox o = new Outbox();
        o.writeByte(p.combatStyle);
        o.writeByte(p.cacheInt("setting_block_global", 1));
        boolean clanInvite = cu.wantClans() && p.cacheBool("p_block_invites", true);
        o.writeByte(clanInvite ? 0 : 1);
        o.writeByte(p.cacheInt("setting_volume_function", 0));
        o.writeByte(p.cacheInt("setting_swipe_rotate_mode", 1));
        o.writeByte(p.cacheInt("setting_swipe_scroll_mode", 1));
        o.writeByte(p.cacheInt("setting_press_delay", 5));
        o.writeByte(p.cacheInt("setting_font_size", 3));
        o.writeByte(bit(p.cacheBool("setting_hold_choose", true)));
        o.writeByte(p.cacheInt("setting_swipe_zoom_mode", 1));
        o.writeByte(p.cacheInt("setting_last_zoom", 125));
        o.writeByte(bit(toggled(cu.batchProgression(), p, "setting_batch_progressbar")));
        o.writeByte(bit(toggled(cl.experienceDropsToggle(), p, "setting_experience_drops")));
        o.writeByte(bit(toggled(cl.showRoofToggle(), p, "setting_showroof")));
        o.writeByte(bit(toggled(cl.fogToggle(), p, "setting_showfog")));
        o.writeByte(cl.groundItemToggle() ? p.cacheInt("setting_ground_items", 0) : 0);
        o.writeByte(bit(toggled(cu.autoMessageSwitchToggle(), p, "setting_auto_messageswitch")));
        o.writeByte(bit(toggled(cu.sideMenuToggle(), p, "setting_side_menu")));
        o.writeByte(bit(toggled(cu.wantKillFeed(), p, "setting_kill_feed")));
        o.writeByte(cl.fightmodeSelectorToggle() ? p.cacheInt("setting_fightmode_selector", 1) : 1);
        o.writeByte(cl.experienceCounterToggle() ? p.cacheInt("setting_experience_counter", 1) : 0);
        o.writeByte(bit(toggled(cu.inventoryCountToggle(), p, "setting_inventory_count")));
        o.writeByte(bit(toggled(cu.showFloatingNametags(), p, "setting_floating_nametags")));
        o.writeByte(bit(p.cacheBool("party_block_invites", false)));
        o.writeByte(bit(p.cacheBool("android_inv_toggle", false)));
        o.writeByte(bit(p.cacheBool("show_npc_kc", false)));
        o.writeByte(bit(cu.wantCustomUi() && p.cacheBool("custom_ui", false)));
        o.writeByte(bit(cu.hideLoginBoxToggle() && p.cacheBool("setting_hide_login_box", false)));
        o.writeByte(bit(blockGlobalFriend(p)));
        // Upstream reads the roof toggle here, not the flicker one (Player.java:3416-3425).
        o.writeByte(bit(toggled(cl.showRoofToggle(), p, "setting_showunderground_flicker")));
        o.writeByte(p.cacheInt("setting_status_bar", 0));
        o.writeByte(bit(p.cacheBool("show_recent_npc_kc", false)));
        o.writeByte(bit(cl.groundItemNames() && p.cacheBool("setting_ground_item_names", false)));
        o.writeByte(bit(cl.wantNatureRuneProtection() && p.cacheBool("want_nature_rune_protection", false)));
        return o.take();
    }

    /** A setting the server offers only with its toggle: the player's choice, true by default; false without the toggle. */
    private static boolean toggled(boolean offered, Player p, String key) {
        return offered && p.cacheBool(key, true);
    }

    /** {@code Player.getBlockGlobalFriend} (Player.java:3334-3347). */
    public boolean blockGlobalFriend(Player p) {
        if (!config.custom().wantGlobalFriend()) {
            return false;
        }
        boolean tutorialIsland = p.inBounds(190, 720, 240, 770);
        if (tutorialIsland && !p.isMod()) {
            return true;
        }
        if (p.totalLevel() < config.game().globalMessageReadingTotalLevelReq() && !p.isPlayerMod()) {
            return true;
        }
        return p.cacheBool("setting_block_global_friend", false);
    }

    // ---- containers and stats ----

    /** An item as a container packet shows it to {@code p}: the amount only for a stack or a note. */
    public Outbound.Shown shown(Player p, Item i) {
        ItemDef def = world.image.definitions().item(i.id);
        int amount = def.isStackable() || i.noted ? displayableStack(i.amount) : 0;
        return new Outbound.Shown(safeItemId(world, p, i.id, i.noted), amount, i.noted, i.wielded);
    }

    /** {@code ItemId.SHANTAY_DESERT_PASS}, {@code BRONZE_ARROWS}, {@code IRON_MACE}, {@code UNOBTANIUM}, {@code UNOBTANIUM_STACKABLE}. */
    private static final int SHANTAY_DESERT_PASS = 1030;
    private static final int BRONZE_ARROWS = 11;
    private static final int IRON_MACE = 0;
    public static final int UNOBTANIUM = 1544;
    public static final int UNOBTANIUM_STACKABLE = 1545;

    /**
     * {@code Item.getSafeItemId} (Item.java:154-165): a client that draws notes sees the catalog id, or past its highest
     * item the unobtanium placeholder; any other sees a note as a desert pass where it has one, the stack that looks most
     * like a note, and an id past its items as bronze arrows when it stacks, else an iron mace
     * ({@code getCatalogIdAuthenticNoting}, Item.java:119-143).
     */
    public static int safeItemId(GameWorld world, Player p, int id, boolean noted) {
        int max = p.profile.maxItemId();
        if (p.profile.notedItems()) {
            if (id <= max) {
                return id;
            }
            return world.image.definitions().item(id).isStackable() || noted ? UNOBTANIUM_STACKABLE : UNOBTANIUM;
        }
        if (noted) {
            return max >= SHANTAY_DESERT_PASS ? SHANTAY_DESERT_PASS : BRONZE_ARROWS;
        }
        if (id <= max) {
            return id;
        }
        return world.image.definitions().item(id).isStackable() ? BRONZE_ARROWS : IRON_MACE;
    }

    /** {@code ActionSender.displayableStack}: a custom client takes the whole amount. */
    private static int displayableStack(int amount) {
        return amount;
    }

    /** {@code sendInventory} (ActionSender.java:967-998). */
    public void sendInventory(Player p) {
        p.send(inventory(p));
    }

    /** The inventory as {@code p} is shown it. */
    public Outbound.Inventory inventory(Player p) {
        List<Outbound.Shown> items = new ArrayList<>(p.inventory.size());
        for (Item i : p.inventory) {
            items.add(shown(p, i));
        }
        return new Outbound.Inventory(items);
    }

    /**
     * {@code Player.checkEquipment} and {@code checkEquipment2} (Player.java:1047-1171): each worn item's
     * level requirements, read on the max levels. Where one fails the whole check is content's, which tells the player
     * and takes the item off, to the inventory, else the bank, else the ground (Player.java:1081-1114, :1157-1168).
     */
    private void checkEquipment(Player p) {
        if (config.retro().noLevelRequirementWield()) {
            return;
        }
        List<Item> worn = worn(p);
        for (Item i : worn) {
            ItemDef d = world.image.definitions().item(i.id);
            if (!meetsLevels(p, i.id, d)) {
                world.checkEquipment.accept(p);
                return;
            }
        }
    }

    /** The level half of the login check ({@link fastrsc.server.player.Wield#meetsLoginLevels}). */
    private boolean meetsLevels(Player p, int id, ItemDef d) {
        return fastrsc.server.player.Wield.meetsLoginLevels(config, d, id, skill -> p.maxLevel[skill]);
    }

    /** {@link #stats(ServerConfig, Player)} under this world's settings. */
    public Outbound.Stats stats(Player p) {
        return stats(config, p);
    }

    /**
     * {@code sendStats} (ActionSender.java:1382-1657): the authentic eighteen, then runecraft and harvesting; the prayer
     * drain where the world has prayers, and the influence the quest points make under its level limit (:1648-1653).
     */
    public static Outbound.Stats stats(ServerConfig config, Player p) {
        if (config.retro().influenceInsteadQp() || config.retro().dividedGoodEvil()) {
            throw new UnsupportedOperationException("the retro skill sets are not modelled");
        }
        return new Outbound.Stats(p.level.clone(), p.maxLevel.clone(), p.xp.clone(), p.questPoints, !config.retro().lacksPrayers(),
                influence(p.questPoints, config.game().playerLevelLimit()));
    }

    /** {@code DataConversions.questPointsToInfluence} (DataConversions.java:63-66): three quarters of the points, 1 to the limit. */
    public static int influence(int questPoints, int levelLimit) {
        return Math.min(Math.max(1, (int) Math.floor(questPoints * 0.75)), levelLimit);
    }

    /** {@code sendEquipmentStats} (ActionSender.java:432-458), with the whole equipment on tab worlds. */
    public void sendEquipmentStats(Player p) {
        p.send(equipmentStats(p));
        if (config.custom().wantEquipmentTab()) {
            sendEquipment(p);
        }
    }

    public Outbound.EquipmentStats equipmentStats(Player p) {
        int armour = 1;
        int aim = 1;
        int power = 1;
        int magic = 1;
        int prayer = 1;
        // Equipment.getArmour and its siblings (Equipment.java:773-877): 1 plus each worn item's bonus.
        for (Item i : worn(p)) {
            ItemDef d = world.image.definitions().item(i.id);
            armour += (int) d.armourBonus();
            aim += d.weaponAimBonus();
            power += d.weaponPowerBonus();
            magic += d.magicBonus();
            prayer += d.prayerBonus();
        }
        return new Outbound.EquipmentStats(Math.max(armour, 1), Math.max(aim, 1), Math.max(power, 1), Math.max(magic, 1),
                Math.max(prayer, 1));
    }

    /** What the player wears: the equipment tab's slots, or the wielded inventory items. */
    private List<Item> worn(Player p) {
        List<Item> out = new ArrayList<>();
        if (config.custom().wantEquipmentTab()) {
            for (Item i : p.equipment) {
                if (i != null) {
                    out.add(i);
                }
            }
        } else {
            for (Item i : p.inventory) {
                if (i.wielded) {
                    out.add(i);
                }
            }
        }
        return out;
    }

    /** {@code sendEquipment} (ActionSender.java:1053-1088). */
    public void sendEquipment(Player p) {
        p.send(equipment(p));
    }

    public Outbound.Equipment equipment(Player p) {
        List<int[]> worn = new ArrayList<>();
        for (Item i : p.equipment) {
            if (i != null) {
                ItemDef d = world.image.definitions().item(i.id);
                worn.add(new int[] {d.wornItemIndex(), i.id, d.isStackable() ? i.amount : 0});
            }
        }
        return new Outbound.Equipment(worn.size(), worn);
    }

    /** {@code sendBankPreset} (ActionSender.java:1014-1050). */
    public Outbound.BankPreset bankPreset(Player p, int slot) {
        return new Outbound.BankPreset(slot, presetSlots(p.presetInventory[slot]), presetSlots(p.presetEquipment[slot]));
    }

    private List<Outbound.Shown> presetSlots(Item[] items) {
        List<Outbound.Shown> out = new ArrayList<>(items.length);
        for (Item i : items) {
            if (i == null || i.id == -1) {
                out.add(null);
                continue;
            }
            ItemDef d = world.image.definitions().item(i.id);
            out.add(new Outbound.Shown(i.id, d.isStackable() || i.noted ? i.amount : 0, i.noted, false));
        }
        return out;
    }

    /** {@code PlayerService.updateUnlockedPlayerSkins} (PlayerService.java:478-517). */
    public static boolean[] unlockedSkinColours(Player p) {
        boolean[] c = new boolean[43];
        for (int i = 0; i < 5; i++) {
            c[i] = true;
        }
        if (p.quests.getOrDefault(PEELING_THE_ONION, 0) == -1) {
            c[35] = true;
            c[37] = true;
            c[38] = true;
            c[40] = true;
        }
        return c;
    }

    private static int bit(boolean b) {
        return b ? 1 : 0;
    }
}
