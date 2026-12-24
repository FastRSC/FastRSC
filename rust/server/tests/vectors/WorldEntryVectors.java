import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.login.Usernames;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Friends;
import fastrsc.server.player.PlayerEvents;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.rng.Streams;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Peer;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.StringJoiner;

/**
 * Writes a login's vectors from the Java server's own classes: players built field by field, each line an operation
 * and, after {@code " = "}, what the Java classes answered; tests/world_entry.rs runs each operation on the Rust port
 * and compares the answer. {@code send} and {@code reattach} are {@code WorldEntry}'s, their answer the bytes in the
 * player's outbox, the join's first view among them: the world is not populated, so each player's view is of the
 * players admitted before it. {@code login}, {@code registered}, {@code joined}, {@code run} and {@code timeouts} are
 * {@code PlayerEvents}', their answer the player's events and what its outbox took. {@code meets} is
 * {@code Wield.meetsLoginLevels} of an item on levels all alike ({@code u}), with attack ({@code a}) or agility
 * ({@code g}) alone under 99, or on three levels only ({@code x}). {@code first} and
 * {@code released} are {@code GameServer.firstLogin} and {@code releasedNameExplanation}, which are private there and
 * written out here again.
 *
 * <p>{@code java -XX:-OmitStackTraceInFastThrow -cp server/build/libs/fastrsc-server.jar
 * rust/server/tests/vectors/WorldEntryVectors.java <data root> > rust/server/tests/vectors/world_entry.txt}: without the
 * flag the JIT drops a thrown exception's message once it has thrown it often, as the file writes it.
 */
public final class WorldEntryVectors {
    static PrintStream out;
    static final Random r = new Random(20261218L);
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final HexFormat HEX = HexFormat.of();

    static GameWorld world;
    static WorldEntry entry;
    static Friends friends;
    static final Map<Long, Peer> peers = new HashMap<>();
    static final List<Player> players = new ArrayList<>();
    static final List<String> calls = new ArrayList<>();
    static int saves;

    static String hex(String s) {
        return s.isEmpty() ? "-" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    static String bytes(byte[] b) {
        return b.length == 0 ? "-" : HEX.formatHex(b);
    }

    static void op(String s) {
        out.println(s);
    }

    static void world(Path dataRoot, String conf) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        entry = new WorldEntry(world, new ViewUpdater(world));
        friends = new Friends(world, entry);
        entry.friends = friends;
        peers.clear();
        players.clear();
        LocalBackbone backbone = new LocalBackbone(List.of(), peers::get);
        friends.wire(backbone, List::of, false);
        world.checkEquipment = p -> calls.add("checkEquipment");
        op("world " + conf);
    }

    static Player player(String name, int version, ClientProfile.LoginLimits limits) {
        int k = players.size();
        long hash = Logins.usernameToHash(name);
        Player p = new Player(name, hash, entry.skills().count(), world.image.definitions().prayers().size());
        players.add(p);
        op("player " + k + " " + hex(name) + " " + hash);
        p.profile = ClientProfile.of(version, limits, false);
        ClientProfile.Family f = p.profile.family();
        int[] keys = {k + 1, 2, 3, 4};
        switch (Codecs.framing(f)) {
            case CUSTOM -> {}
            case ISAAC -> p.out.authentic(new Isaac(keys), f);
            case CLEAR, U16 -> p.out.plain(Codecs.framing(f), Codecs.generator(f, world));
        }
        op("profile " + k + " " + version + " " + limits.maxItemId() + " " + limits.maxNpcId() + " " + limits.maxSceneryId() + " "
                + limits.maxBoundaryId() + " " + limits.maxAnimationId() + " " + limits.maxSkinColor() + " " + limits.androidClient());
        return p;
    }

    static int k(Player p) {
        return players.indexOf(p);
    }

    static void pos(Player p, int x, int y) {
        p.x = x;
        p.y = y;
        op("pos " + k(p) + " " + x + " " + y);
    }

    static void stat(Player p, int skill, int level, int max, long xp) {
        p.level[skill] = level;
        p.maxLevel[skill] = max;
        p.xp[skill] = xp;
        op("stat " + k(p) + " " + skill + " " + level + " " + max + " " + xp);
    }

    static void misc(Player p, int fatigue, int combatStyle, int questPoints, int npcKills, int ironMan, int ironManRestriction,
            int groupId, long lastLogin, long lastRecovery, String lastIp, int usernameChangeType) {
        p.fatigue = fatigue;
        p.combatStyle = combatStyle;
        p.questPoints = questPoints;
        p.npcKills = npcKills;
        p.ironMan = ironMan;
        p.ironManRestriction = ironManRestriction;
        p.groupId = groupId;
        p.lastLogin = lastLogin;
        p.lastRecoveryChangeRequest = lastRecovery;
        p.lastIp = lastIp;
        p.usernameChangeType = usernameChangeType;
        op("misc " + k(p) + " " + fatigue + " " + combatStyle + " " + questPoints + " " + npcKills + " " + ironMan + " "
                + ironManRestriction + " " + groupId + " " + lastLogin + " " + lastRecovery + " " + hex(lastIp) + " " + usernameChangeType);
    }

    static void flags(Player p, boolean changingAppearance, boolean sleeping) {
        p.changingAppearance = changingAppearance;
        p.sleeping = sleeping;
        op("flags " + k(p) + " " + changingAppearance + " " + sleeping);
    }

    static void settings(Player p, boolean a, boolean b, boolean c, int[] privacy) {
        p.gameSettings[0] = a;
        p.gameSettings[1] = b;
        p.gameSettings[2] = c;
        System.arraycopy(privacy, 0, p.privacy, 0, 5);
        op("settings " + k(p) + " " + a + " " + b + " " + c + " " + privacy[0] + " " + privacy[1] + " " + privacy[2] + " "
                + privacy[3] + " " + privacy[4]);
    }

    static void pray(Player p, int i) {
        p.prayers[i] = true;
        op("pray " + k(p) + " " + i);
    }

    static void inv(Player p, int id, int amount, boolean noted, boolean wielded) {
        p.inventory.add(new Item(id, amount, noted, wielded));
        op("inv " + k(p) + " " + id + " " + amount + " " + noted + " " + wielded);
    }

    static void eq(Player p, int slot, int id, int amount) {
        p.equipment[slot] = new Item(id, amount, false, true);
        op("eq " + k(p) + " " + slot + " " + id + " " + amount);
    }

    static void preset(Player p, boolean equipment, int preset, int slot, int id, int amount, boolean noted) {
        (equipment ? p.presetEquipment : p.presetInventory)[preset][slot] = new Item(id, amount, noted, false);
        op("preset " + k(p) + " " + equipment + " " + preset + " " + slot + " " + id + " " + amount + " " + noted);
    }

    static void quest(Player p, int id, int stage) {
        p.quests.put(id, stage);
        op("quest " + k(p) + " " + id + " " + stage);
    }

    static void friend(Player p, long hash, String name, String former) {
        p.friends.put(hash, name);
        if (former != null) {
            p.friendFormerNames.put(hash, former);
        }
        op("friend " + k(p) + " " + hash + " " + hex(name) + " " + (former == null ? "~" : hex(former)));
    }

    static void ignore(Player p, long hash, Long formerHash) {
        p.ignores.add(hash);
        if (formerHash != null) {
            p.ignoreFormerHashes.put(hash, formerHash);
        }
        op("ignore " + k(p) + " " + hash + " " + (formerHash == null ? "~" : formerHash.toString()));
    }

    static void cache(Player p, String key, Object value) {
        p.cache.put(key, value);
        String v = switch (value) {
            case Integer i -> "i " + i;
            case Long l -> "l " + l;
            case Boolean b -> "b " + b;
            case String s -> "s " + hex(s);
            default -> throw new IllegalArgumentException();
        };
        op("cache " + k(p) + " " + key + " " + v);
    }

    static void peer(long hash, int blockPrivate, boolean friendsWith, String worldName, int worldNumber) {
        peers.put(hash, new Peer() {
            @Override
            public long usernameHash() {
                return hash;
            }

            @Override
            public String username() {
                return Usernames.hashToUsername(hash);
            }

            @Override
            public String formerName() {
                return "";
            }

            @Override
            public int blockPrivate() {
                return blockPrivate;
            }

            @Override
            public boolean friendsWith(long usernameHash) {
                return friendsWith;
            }

            @Override
            public boolean ignoring(long usernameHash) {
                return false;
            }

            @Override
            public boolean isMod() {
                return false;
            }

            @Override
            public boolean hasElevatedPrivileges() {
                return false;
            }

            @Override
            public int icon() {
                return 0;
            }

            @Override
            public int index() {
                return 0;
            }

            @Override
            public Backbone.World world() {
                return worldName == null ? null : new Backbone.World(worldNumber, worldName);
            }
        });
        op("peer " + hash + " " + blockPrivate + " " + friendsWith + " " + (worldName == null ? "~" : hex(worldName)) + " " + worldNumber);
    }

    static void times(Player p, long lastClientActivity, long lastMoved, long lastSaveTime, long lastTimedEvent) {
        p.lastClientActivity = lastClientActivity;
        p.lastMoved = lastMoved;
        p.lastSaveTime = lastSaveTime;
        p.lastTimedEvent = lastTimedEvent;
        op("times " + k(p) + " " + lastClientActivity + " " + lastMoved + " " + lastSaveTime + " " + lastTimedEvent);
    }

    static String events(Player p) {
        StringJoiner j = new StringJoiner(",", "[", "]");
        for (GameEvent e : world.events.playerEvents(p)) {
            j.add(e.name().replace(' ', '_') + "/" + e.delayTicks() + "/" + e.ticksBeforeRun() + "/" + e.running());
        }
        return j.toString();
    }

    static String thrown(RuntimeException e) {
        return "!" + e.toString().replace(' ', '_');
    }

    static String took() {
        String s = String.join(",", calls);
        calls.clear();
        return s.isEmpty() ? "-" : s;
    }

    interface Call {
        void run();
    }

    /** {@code name k}, answered {@code ok} or what was thrown. */
    static void tried(String name, Player p, Call c) {
        String result = "ok";
        try {
            c.run();
        } catch (RuntimeException e) {
            result = thrown(e);
        }
        op(name + " " + k(p) + " = " + result);
    }

    static void state(Player p) {
        StringBuilder b = new StringBuilder();
        b.append(p.x).append(' ').append(p.y).append(' ').append(p.changingAppearance).append(' ').append(p.sleeping).append(' ')
                .append(p.openPkPoints).append(' ').append(p.out.toldOnTutorial).append(' ').append(p.out.toldOnBlackHole).append(' ')
                .append(p.appearanceChanged).append(' ').append(p.prayerDrain).append(' ').append(p.currentLogin).append(' ')
                .append(p.skullEvent != null).append(' ').append(p.chargeEvent != null).append(' ').append(p.warnedToMove).append(' ')
                .append(p.unregisterRequested).append(' ').append(p.unregisterForce).append(' ').append(p.stillTicks).append(' ')
                .append(p.activity).append(' ').append(p.hpUpdate).append(" priv");
        for (int v : p.privacy) {
            b.append(v);
        }
        b.append(" skin");
        for (boolean c : p.unlockedSkinColours) {
            b.append(c ? '1' : '0');
        }
        b.append(" lv");
        for (int v : p.level) {
            b.append(v).append('.');
        }
        b.append(" inv");
        for (Item i : p.inventory) {
            b.append(i.id).append('*').append(i.amount).append(i.noted ? "n" : "").append(i.wielded ? "w" : "").append('.');
        }
        b.append(" cache");
        for (Map.Entry<String, Object> e : p.cache.entrySet()) {
            b.append(e.getKey()).append(':').append(e.getValue().getClass().getSimpleName()).append(':').append(e.getValue()).append(';');
        }
        op("state " + k(p) + " = " + b.toString().replace(' ', '_'));
    }

    /** {@code GameServer.firstLogin}. */
    static void first(Player p) {
        if (p.lastLogin == 0L) {
            if (world.config.retro().arriveLumbridge()) {
                p.x = world.config.custom().respawnLocationX();
                p.y = world.config.custom().respawnLocationY();
            } else {
                p.x = 216;
                p.y = 744;
            }
            p.changingAppearance = true;
        }
        op("first " + k(p) + " = " + p.x + " " + p.y + " " + p.changingAppearance);
    }

    /** {@code GameServer.releasedNameExplanation}. */
    static void released(Player p) {
        String why = switch (p.usernameChangeType) {
            case 3 -> "@cya@Your account was deemed inactive and the name claimed by someone else.";
            case 1 -> "@cya@Your account name was deemed inappropriate and has been changed.";
            default -> null;
        };
        if (why != null) {
            p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, why));
            p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, "@cya@Your username is now @ora@" + p.username
                    + "@cya@ but can be changed with @mag@::rename"));
            p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, "@cya@Log in with your new username to stop receiving this message."));
        }
        op("released " + k(p) + " = " + bytes(p.out.take()));
    }

    /** The player in the world list's place and its region, as its admission puts it before {@code sendLogin}. */
    static void admit(Player p, int index) {
        p.index = index;
        p.loggedIn = true;
        world.regions.moved(p);
        op("admit " + k(p) + " " + index);
    }

    static void send(Player p, boolean reattach) {
        String result = "ok";
        try {
            if (reattach) {
                entry.sendReattached(p);
            } else {
                entry.send(p);
            }
        } catch (RuntimeException e) {
            result = thrown(e);
        }
        op((reattach ? "reattach " : "send ") + k(p) + " = " + result + " " + took() + " " + bytes(p.out.take()));
    }

    static void run(Player p, int ticks) {
        for (int i = 0; i < ticks; i++) {
            world.advanceTick();
            world.events.runPlayer(p);
            world.events.cleanup();
        }
        op("run " + k(p) + " " + ticks + " = " + events(p) + " " + bytes(p.out.take()));
    }

    static void timeouts(Player p, int ticks) {
        saves = 0;
        for (int i = 0; i < ticks; i++) {
            world.advanceTick();
            PlayerEvents.updateTimeouts(world, p, q -> saves++, null);
        }
        op("timeouts " + k(p) + " " + ticks + " = " + saves + " " + bytes(p.out.take()));
    }

    static final int[] VERSIONS = {38, 40, 69, 115, 140, 177, 196, 197, 199, 201, 202, 203, 233, 235, 10009, 10111};
    static final int KITTEN = 1096;

    static int itemId(int items) {
        int id = r.nextInt(items);
        return id == KITTEN ? 0 : id;
    }

    /** A character that has played: everything a login reads, at random. */
    static void veteran(Player p, int version) {
        int items = world.image.definitions().items().size();
        int skills = p.level.length;
        int[] groups = {0, 1, 8, 10, 10, 10, 2, 3};
        int[][] places = {{120, 648}, {215, 740}, {200, 730}, {305, 3300}, {220, 440}, {100, 300}, {122, 509}};
        int[] place = places[r.nextInt(places.length)];
        pos(p, place[0], place[1]);
        boolean stayWithinLevels = r.nextInt(4) != 0;
        for (int s = 0; s < skills; s++) {
            int max = 1 + r.nextInt(99);
            int level = r.nextInt(3) == 0 ? Math.max(0, max + r.nextInt(7) - 3) : max;
            stat(p, s, level, max, r.nextInt(20_000_000) * 4L);
        }
        misc(p, r.nextInt(150_001), r.nextInt(4), r.nextInt(130), r.nextInt(100_000), r.nextInt(4), r.nextInt(2), groups[r.nextInt(groups.length)],
                CLOCK_ORIGIN / 1000 - r.nextInt(40) * 86_400L - r.nextInt(86_400),
                r.nextInt(3) == 0 ? CLOCK_ORIGIN / 1000 - r.nextInt(20) * 86_400L : 0, "10.0." + r.nextInt(256) + "." + r.nextInt(256),
                new int[] {-1, -1, 0, 1, 3}[r.nextInt(5)]);
        flags(p, r.nextInt(6) == 0, r.nextInt(4) == 0);
        settings(p, r.nextBoolean(), r.nextBoolean(), r.nextBoolean(), new int[] {r.nextInt(3), r.nextInt(3), r.nextInt(3), r.nextInt(3),
            r.nextInt(3)});
        for (int i = 0; i < p.prayers.length; i++) {
            if (r.nextInt(5) == 0) {
                pray(p, i);
            }
        }
        boolean tab = world.config.custom().wantEquipmentTab();
        int n = r.nextInt(31);
        for (int i = 0; i < n; i++) {
            int id = itemId(items);
            var def = world.image.definitions().item(id);
            boolean wield = !tab && def.isWearable() && r.nextInt(3) == 0
                    && (!stayWithinLevels || WorldEntryVectors.meets(p, def, id));
            inv(p, id, def.isStackable() || r.nextInt(5) == 0 ? 1 + r.nextInt(100_000) : 1, r.nextInt(6) == 0, wield);
        }
        if (tab) {
            for (int slot = 0; slot < p.equipment.length; slot++) {
                if (r.nextInt(3) == 0) {
                    int id = itemId(items);
                    var def = world.image.definitions().item(id);
                    if (!stayWithinLevels || WorldEntryVectors.meets(p, def, id)) {
                        eq(p, slot, id, def.isStackable() ? 1 + r.nextInt(5000) : 1);
                    }
                }
            }
            for (int preset = 0; preset < Player.BANK_PRESETS; preset++) {
                for (int slot = 0; slot < Player.INVENTORY_SIZE; slot++) {
                    if (r.nextInt(4) == 0) {
                        preset(p, false, preset, slot, r.nextInt(12) == 0 ? -1 : itemId(items), 1 + r.nextInt(900), r.nextInt(5) == 0);
                    }
                }
                for (int slot = 0; slot < Player.EQUIPMENT_SLOTS; slot++) {
                    if (r.nextInt(3) == 0) {
                        preset(p, true, preset, slot, r.nextInt(12) == 0 ? -1 : itemId(items), 1 + r.nextInt(900), false);
                    }
                }
            }
        }
        int quests = world.image.quests().quests().size();
        for (int i = r.nextInt(25); i > 0; i--) {
            quest(p, r.nextInt(quests + 4), r.nextInt(3) == 0 ? -1 : r.nextInt(12));
        }
        if (r.nextBoolean()) {
            quest(p, 51, r.nextBoolean() ? -1 : 2);
        }
        if (r.nextInt(3) != 0) {
            friend(p, Long.MIN_VALUE, "Global$", r.nextBoolean() ? "" : null);
        }
        String[] names = {"zezima", "Bluerose13x", "lightning", "N0valyfe", "kofi", "Tks", "the old nite", "rab", "gugge", "shiryu26"};
        for (String name : names) {
            if (r.nextInt(3) == 0) {
                continue;
            }
            long hash = Logins.usernameToHash(name);
            friend(p, hash, r.nextBoolean() ? name : Usernames.hashToUsername(hash), new String[] {null, "", name, "Old " + name}[r.nextInt(4)]);
            if (r.nextInt(3) != 0 && !peers.containsKey(hash)) {
                boolean elsewhere = r.nextInt(3) == 0;
                peer(hash, r.nextInt(3), r.nextBoolean(), elsewhere ? "Other World" : null, elsewhere ? 2 + r.nextInt(3) : 0);
            }
        }
        for (int i = r.nextInt(6); i > 0; i--) {
            long hash = Logins.usernameToHash(names[r.nextInt(names.length)] + i);
            ignore(p, hash, new Long[] {0L, hash, Logins.usernameToHash("was " + i)}[r.nextInt(3)]);
        }
        String[] bools = {"freezexp", "p_block_invites", "setting_hold_choose", "setting_batch_progressbar", "setting_experience_drops",
            "setting_showroof", "setting_showfog", "setting_auto_messageswitch", "setting_side_menu", "setting_kill_feed",
            "setting_inventory_count", "setting_floating_nametags", "party_block_invites", "android_inv_toggle", "show_npc_kc", "custom_ui",
            "setting_hide_login_box", "setting_block_global_friend", "setting_showunderground_flicker", "show_recent_npc_kc",
            "setting_ground_item_names", "want_nature_rune_protection", "setting_block_all_chat", "setting_hide_all_status",
            "tutorial_appearance"};
        for (String key : bools) {
            if (r.nextInt(4) == 0) {
                cache(p, key, r.nextBoolean());
            }
        }
        String[] ints = {"setting_block_global", "setting_volume_function", "setting_swipe_rotate_mode", "setting_swipe_scroll_mode",
            "setting_press_delay", "setting_font_size", "setting_swipe_zoom_mode", "setting_last_zoom", "setting_ground_items",
            "setting_fightmode_selector", "setting_experience_counter", "setting_status_bar", "pk_mode", "pk_changes_left"};
        for (String key : ints) {
            if (r.nextInt(4) == 0) {
                cache(p, key, r.nextInt(5) == 0 ? r.nextInt(400) - 100 : r.nextInt(4));
            }
        }
        switch (r.nextInt(8)) {
            case 0 -> cache(p, "setting_hide_online", 1);
            case 1 -> cache(p, "setting_hide_online", "2");
            case 2 -> cache(p, "setting_hide_online", 0);
            case 3 -> cache(p, "setting_hide_online", 258);
            default -> {}
        }
        if (r.nextInt(4) == 0) {
            cache(p, "openpk_points", r.nextInt(3) == 0 ? 0L : (long) r.nextInt(1_000_000));
        }
        if (r.nextInt(3) == 0) {
            cache(p, "skull_remaining", r.nextInt(4) == 0 ? 0L : 1L + r.nextInt(1_200_000));
        }
        if (r.nextInt(3) == 0) {
            cache(p, "charge_remaining", r.nextInt(4) == 0 ? -5L : 1L + r.nextInt(60_000));
        }
        if (r.nextInt(5) == 0) {
            cache(p, "desert_heat_counter", (long) r.nextInt(140));
        }
    }

    static boolean meets(Player p, fastrsc.world.defs.ItemDef def, int id) {
        try {
            return fastrsc.server.player.Wield.meetsLoginLevels(world.config, def, id, skill -> p.maxLevel[skill]);
        } catch (ArrayIndexOutOfBoundsException e) {
            // A requirement in a skill the world has not: worn only by the characters that may fail the check.
            return false;
        }
    }

    /** A login from its answer to its join, as {@code Logins} and {@code GameServer.publish} order it. */
    static void login(Player p, int index, boolean reattachToo) {
        tried("lvalidate", p, () -> PlayerEvents.validateLogin(p));
        // Logins.loaded sets the colours a login unlocks before it answers.
        p.unlockedSkinColours = WorldEntry.unlockedSkinColours(p);
        op("unlocked " + k(p));
        PlayerEvents.loggedIn(world, p, entry.skills(), null);
        op("login " + k(p) + " = " + events(p));
        tried("evalidate", p, () -> PlayerEvents.validate(p));
        tried("validate", p, () -> entry.validate(p));
        first(p);
        admit(p, index);
        PlayerEvents.registered(world, p);
        op("registered " + k(p) + " = " + events(p));
        send(p, false);
        state(p);
        PlayerEvents.joined(world, p, null, null);
        op("joined " + k(p) + " = " + events(p));
        released(p);
        state(p);
        if (reattachToo) {
            send(p, true);
            state(p);
        }
    }

    static boolean quiet(Player p) {
        for (boolean on : p.prayers) {
            if (on) {
                return false;
            }
        }
        return !p.inBounds(48, 721, 189, 815);
    }

    static void scenarios(Path dataRoot, String conf) throws Exception {
        world(dataRoot, conf);
        int index = 1;
        ClientProfile.LoginLimits limited = new ClientProfile.LoginLimits(1289, 794, 1188, 213, 229, 4, false);
        ClientProfile.LoginLimits android = new ClientProfile.LoginLimits(1400, 800, 1200, 220, 300, 10, true);
        for (int version : VERSIONS) {
            ClientProfile.LoginLimits[] limits = version >= 10000 ? new ClientProfile.LoginLimits[] {ClientProfile.LoginLimits.NONE, limited,
                android} : new ClientProfile.LoginLimits[] {ClientProfile.LoginLimits.NONE};
            for (ClientProfile.LoginLimits l : limits) {
                Player fresh = player("New " + version + " " + index, version, l);
                for (int s = 0; s < fresh.level.length; s++) {
                    int min = entry.skills().minLevels()[s];
                    stat(fresh, s, min, min, 0);
                }
                login(fresh, index++, true);
                run(fresh, 3);
                for (int n = 0; n < 4; n++) {
                    Player p = player("Vet " + version + " " + index, version, l);
                    veteran(p, version);
                    if (p.cache.containsKey("poisoned")) {
                        throw new IllegalStateException();
                    }
                    login(p, index++, n == 0);
                    if (quiet(p)) {
                        run(p, 120);
                        state(p);
                        run(p, 240);
                        state(p);
                        long now = world.gameTime();
                        boolean active = r.nextBoolean();
                        times(p, active ? now + 10_000_000 : now - r.nextInt(40_000), now - r.nextInt(700_000),
                                now - r.nextInt(400_000), Long.MAX_VALUE / 4);
                        timeouts(p, 5);
                        state(p);
                        timeouts(p, 700);
                        state(p);
                    }
                }
            }
        }
        idlers(index);
        faults();
        levels();
    }

    /** Players with nothing on but a skull and a charge about to end, through their events and every time-out. */
    static void idlers(int index) {
        int[] versions = {10111, 235, 203, 177, 69, 38};
        for (int n = 0; n < 18; n++) {
            Player p = player("Idle " + n, versions[n % versions.length], ClientProfile.LoginLimits.NONE);
            for (int s = 0; s < p.level.length; s++) {
                stat(p, s, 10 + r.nextInt(5), 12, 4000);
            }
            pos(p, 120 + n, 648);
            misc(p, 0, 0, 0, 0, 0, 1, new int[] {10, 10, 10, 1, 2}[r.nextInt(5)], CLOCK_ORIGIN / 1000 - 500, 0, "127.0.0.1", -1);
            if (n % 3 != 0) {
                cache(p, "skull_remaining", 1L + r.nextInt(90_000));
            }
            if (n % 3 != 1) {
                cache(p, "charge_remaining", 1L + r.nextInt(90_000));
            }
            login(p, index++, false);
            run(p, 60);
            state(p);
            run(p, 200);
            state(p);
            long now = world.gameTime();
            times(p, r.nextInt(3) == 0 ? now - r.nextInt(60_000) : now + 10_000_000, now - r.nextInt(800_000), now - r.nextInt(400_000),
                    Long.MAX_VALUE / 4);
            timeouts(p, 5);
            state(p);
            timeouts(p, 300);
            state(p);
            timeouts(p, 700);
            state(p);
        }
    }

    /** The login's level check of each item that is worn, on levels all alike and with attack or agility alone low. */
    static void levels() {
        int skills = entry.skills().count();
        int items = world.image.definitions().items().size();
        for (int id = 0; id < items; id++) {
            var def = world.image.definitions().item(id);
            if (!def.isWearable() && id % 16 != 0) {
                continue;
            }
            for (String mode : new String[] {"u1", "u40", "u99", "a1", "a45", "g1", "g45", "x"}) {
                int[] levels = new int[mode.equals("x") ? 3 : skills];
                int value = mode.equals("x") ? 99 : Integer.parseInt(mode.substring(1));
                java.util.Arrays.fill(levels, mode.charAt(0) == 'u' ? value : 99);
                if (mode.charAt(0) == 'a') {
                    levels[0] = value;
                } else if (mode.charAt(0) == 'g') {
                    levels[16] = value;
                }
                String result;
                try {
                    int item = id;
                    result = String.valueOf(fastrsc.server.player.Wield.meetsLoginLevels(world.config, def, item, skill -> levels[skill]));
                } catch (RuntimeException e) {
                    result = thrown(e);
                }
                op("meets " + id + " " + mode + " = " + result);
            }
        }
    }

    /** What a login's validation refuses, and what its join then does without it. */
    static void faults() {
        int index = 900;
        Object[][] bad = {{"setting_hide_online", 7L}, {"setting_hide_online", "x1"}, {"setting_hide_online", true},
            {"openpk_points", 5}, {"skull_remaining", 9}, {"charge_remaining", "3"}, {"desert_heat_counter", 4}};
        for (Object[] b : bad) {
            Player p = player("Bad " + index, 10010, ClientProfile.LoginLimits.NONE);
            for (int s = 0; s < p.level.length; s++) {
                stat(p, s, 10, 10, 4000);
            }
            misc(p, 0, 0, 0, 0, 0, 1, 10, CLOCK_ORIGIN / 1000 - 500, 0, "127.0.0.1", -1);
            cache(p, (String) b[0], b[1]);
            tried("lvalidate", p, () -> PlayerEvents.validateLogin(p));
            tried("evalidate", p, () -> PlayerEvents.validate(p));
            tried("validate", p, () -> entry.validate(p));
            admit(p, index++);
            tried("tregistered", p, () -> PlayerEvents.registered(world, p));
            send(p, false);
            state(p);
            tried("tjoined", p, () -> PlayerEvents.joined(world, p, null, null));
            state(p);
        }
        Player poisoned = player("Bad " + index, 10010, ClientProfile.LoginLimits.NONE);
        cache(poisoned, "poisoned", "4x");
        tried("lvalidate", poisoned, () -> PlayerEvents.validateLogin(poisoned));
        Player unequipped = player("Weak " + index, 10010, ClientProfile.LoginLimits.NONE);
        for (int s = 0; s < unequipped.level.length; s++) {
            stat(unequipped, s, 1, 1, 0);
        }
        misc(unequipped, 0, 0, 0, 0, 0, 1, 10, CLOCK_ORIGIN / 1000 - 500, 0, "127.0.0.1", -1);
        // A rune 2-handed sword.
        if (world.config.custom().wantEquipmentTab()) {
            eq(unequipped, 4, 81, 1);
        } else {
            inv(unequipped, 81, 1, false, true);
        }
        admit(unequipped, index);
        send(unequipped, false);
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        for (int[] t : new int[][] {{640, 300000}, {430, 600000}, {640, 0}, {600, 300000}, {100, 1}, {640, 299999}, {1, 60000}}) {
            PlayerEvents.IdleTimer timer = PlayerEvents.idleTimer(t[0], t[1]);
            op("idle " + t[0] + " " + t[1] + " = " + timer.countsFights() + " " + timer.timeOutTicks());
        }
        for (long[] t : new long[][] {{CLOCK_ORIGIN, 0}, {CLOCK_ORIGIN, CLOCK_ORIGIN / 1000 - 86400 * 3}, {86_400_000L * 5 + 7, 0},
            {CLOCK_ORIGIN, CLOCK_ORIGIN / 1000}, {CLOCK_ORIGIN, -40}, {0, 0}}) {
            java.lang.reflect.Method m = WorldEntry.class.getDeclaredMethod("daysSinceRecoveryChange", long.class, long.class);
            m.setAccessible(true);
            op("recovery " + t[0] + " " + t[1] + " = " + m.invoke(null, t[0], t[1]));
        }
        for (int[] t : new int[][] {{0, 99}, {1, 99}, {2, 99}, {3, 99}, {130, 99}, {140, 99}, {140, 135}, {-9, 10}, {5, 0}}) {
            op("influence " + t[0] + " " + t[1] + " = " + WorldEntry.influence(t[0], t[1]));
        }
        for (String conf : new String[] {"uranium.conf", "rsccabbage.conf", "default.conf"}) {
            scenarios(Path.of(args[0]), conf);
        }
        out.flush();
        System.exit(0);
    }
}
