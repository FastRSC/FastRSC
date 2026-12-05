package fastrsc.server.staff;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The staff commands a deployment turns off, a deliberate deviation (design §2, D-staff-commands): upstream runs every
 * branch of its six staff command plugins under the plugin's rank test (Admins.java:86-88, Development.java:40-42,
 * Event.java:124-126, Moderator.java:49-51, PlayerModerator.java:40-42, SuperModerator.java:37-39).
 *
 * <p>A key {@code staff_command_<name>: on|off} names a command by its name in {@code docs/deploy.md}'s list, and switches
 * the whole branch that takes it: its aliases follow it. Each key is on unless set, so a conf that sets none runs
 * upstream's commands. A key that names no command, an alias, or a value other than {@code on} or {@code off} is refused
 * as the world boots. The table holds every branch of the six plugins' {@code onCommand} chains, in their order, but
 * {@code Admins}'s {@code ::follow}, a test command of this server's; {@code ::possess}'s branch is split so that
 * {@code ::possessnpc} and its two aliases have a key of their own (Event.java:185), and the {@code Event} plugin's
 * branch for the one account named "shar" (Event.java:177) follows {@code ::bank}. A name two branches of a plugin
 * take is the first's ({@code ::grouptele} and {@code ::grouptp}, Event.java:197, :201).
 *
 * <p>{@code staff_auction_delete: on|off} is the auction house's staff delete (opcode 199, InterfaceOptionHandler.java:301, :351-354),
 * and an admin's cancel of another's listing, which is one (D-auction-staff-cancel); off answered as a non-moderator's
 * (ModeratorDeleteAuctionTask.java:28-30).
 */
public final class StaffCommands {

    /** The keys' prefix. */
    public static final String PREFIX = "staff_command_";
    /** The auction house's staff delete. */
    public static final String AUCTION_DELETE = "staff_auction_delete";
    /** The staff items' keys' prefix. */
    public static final String ITEM_PREFIX = "staff_item_";

    /**
     * The staff powers of items and of what staff use them on, each switched by {@code staff_item_<name>: on|off}, a
     * deliberate deviation (design §2, D-staff-items): off, the staff member is answered as upstream answers a player.
     * {@code resetcrystal}: the reset crystal's smiting and scenery resets, and the superchisel's ResetCrystal option
     * (ResetCrystal.java:56, :73, :82, :114, Superchisel.java:73); {@code superchisel}: the superchisel used on Reldo and
     * Reldo's gift of one (Superchisel.java:344, Reldo.java:231); {@code fluffs}: Fluffs released on a player and the list
     * of players online (Fluffs.java:27, :54); {@code biggum}: Biggum Flodrot's developer options of the Combat Odyssey
     * (CombatOdyssey.java:390, :397, :454, :514); {@code partychest}: an administrator's untradable items put in the Seers
     * and event party chests (SeersPartyChest.java:25, EventPartyChest.java:26).
     */
    public static final Set<String> ITEMS = Set.of("resetcrystal", "superchisel", "fluffs", "biggum", "partychest");

    /** The upstream package of the staff command plugins. */
    public static final String PLUGINS = "com.openrsc.server.plugins.authentic.commands.";
    private static final String PLAYER_MOD = "PlayerModerator";
    private static final String MOD = "Moderator";
    private static final String SUPER_MOD = "SuperModerator";
    private static final String ADMIN = "Admins";
    private static final String EVENT = "Event";
    private static final String DEV = "Development";

    /**
     * A branch of a plugin's chain, or the part of it a key switches.
     *
     * @param plugin the plugin class's simple name
     * @param key the command's name in the keys
     * @param names the names it takes, lower-case as the command trigger gives them, {@code key} first unless it is
     *     another plugin's
     * @param prefix whether each name is a prefix ({@code command.toLowerCase().startsWith}) rather than the whole name
     */
    public record Branch(String plugin, String key, List<String> names, boolean prefix) {}

    /** Every branch, by plugin in upstream's order of the files' chains. */
    public static final List<Branch> BRANCHES = List.of(
            named(PLAYER_MOD, "gmute"),
            named(PLAYER_MOD, "ungmute"),
            named(PLAYER_MOD, "mute"),
            named(PLAYER_MOD, "unmute"),
            named(PLAYER_MOD, "muteall"),
            named(PLAYER_MOD, "unmuteall"),
            named(PLAYER_MOD, "alert"),
            named(PLAYER_MOD, "set_icon"),
            named(PLAYER_MOD, "redhat", "rhel"),
            named(PLAYER_MOD, "robe", "setrobe", "setrobes"),
            named(PLAYER_MOD, "becomenpc", "morph", "morphnpc"),
            named(PLAYER_MOD, "becomegod"),
            named(PLAYER_MOD, "speaktongues"),
            named(PLAYER_MOD, "restorehumanity", "resetappearance"),
            named(PLAYER_MOD, "become"),
            named(PLAYER_MOD, "check"),
            named(PLAYER_MOD, "uptime"),
            named(MOD, "say"),
            named(MOD, "summon"),
            named(MOD, "info", "about"),
            named(MOD, "inventory"),
            named(MOD, "bank"),
            named(MOD, "announcement", "announce", "anouncement", "anounce"),
            named(MOD, "systemmessage", "sysmes"),
            named(MOD, "kick"),
            named(MOD, "stayin"),
            named(MOD, "wilderness"),
            named(MOD, "queuesleepword", "qs", "queuesleepwordspecial", "qss"),
            named(MOD, "listspecialsleepwords", "qssls", "lsqss"),
            named(MOD, "forcesleep"),
            prefix(MOD, "defineslot"),
            prefix(MOD, "tpnpc"),
            named(MOD, "ban"),
            named(MOD, "unban"),
            named(MOD, "renameplayer", "rename", "rp", "rn", "ren", "renameuser", "renamechar"),
            named(MOD, "badname", "offensivename", "inappropriatename"),
            named(MOD, "freename", "releasename", "freeusername"),
            named(MOD, "quest", "getquest", "checkquest"),
            named(MOD, "getcache", "gcache", "checkcache"),
            named(MOD, "fatigue"),
            named(MOD, "removeformername"),
            named(MOD, "appearance", "changeappearance"),
            named(MOD, "summonall"),
            named(MOD, "returnall"),
            named(MOD, "jail"),
            named(MOD, "release"),
            named(MOD, "addbadword"),
            named(MOD, "removebadword"),
            named(MOD, "addgoodword"),
            named(MOD, "removegoodword"),
            named(MOD, "syncgoodwordsbadwords", "sgb"),
            named(MOD, "addalertword"),
            named(MOD, "removealertword"),
            named(MOD, "togglespacefiltering"),
            named(MOD, "gettutorial"),
            named(MOD, "toggletutorial"),
            named(MOD, "babymode"),
            named(MOD, "reloadsslcert", "refreshsslcert"),
            named(SUPER_MOD, "setcache", "scache", "storecache"),
            named(SUPER_MOD, "deletecache", "dcache", "removecache", "rcache"),
            named(SUPER_MOD, "setquest", "queststage", "setqueststage", "resetquest", "resetq"),
            named(SUPER_MOD, "questcomplete", "questcom"),
            named(SUPER_MOD, "completeallquests"),
            named(SUPER_MOD, "viewipbans"),
            named(SUPER_MOD, "unbanall"),
            named(SUPER_MOD, "banall"),
            named(SUPER_MOD, "ipban", "banip"),
            named(SUPER_MOD, "syncipbans", "sip"),
            named(SUPER_MOD, "viewipmutes"),
            named(SUPER_MOD, "ipmute", "muteip"),
            named(SUPER_MOD, "syncipmutes", "sipm"),
            named(SUPER_MOD, "ipcount"),
            named(SUPER_MOD, "simlogin"),
            named(SUPER_MOD, "simregister"),
            named(SUPER_MOD, "cleanidle", "cleanidleconns", "cleanidleconnections"),
            named(ADMIN, "saveall"),
            named(ADMIN, "holidaydrop"),
            named(ADMIN, "stopholidaydrop", "cancelholidaydrop", "christmasiscancelled"),
            named(ADMIN, "cabbagehalloweendrop"),
            named(ADMIN, "restart"),
            named(ADMIN, "grounditem", "gi", "gitem"),
            named(ADMIN, "removegrounditem", "rgi", "rgitem", "rgrounditem", "removegi", "removegitem"),
            named(ADMIN, "shutdown"),
            named(ADMIN, "update"),
            named(ADMIN, "clearipbans"),
            named(ADMIN, "viewipban", "checkipban"),
            named(ADMIN, "viewipbanslist", "viewipbanlist", "checkipbanslist", "checkipbanlist"),
            named(ADMIN, "clearipmutes"),
            named(ADMIN, "viewipmute", "checkipmute"),
            named(ADMIN, "viewipmuteslist", "viewipmutelist", "checkipmuteslist", "checkipmutelist"),
            named(ADMIN, "fixloggedincount"),
            named(ADMIN, "getloggedincount"),
            named(ADMIN, "item"),
            named(ADMIN, "ritem"),
            named(ADMIN, "rbitem"),
            named(ADMIN, "swapitem"),
            named(ADMIN, "certeditem", "noteditem"),
            named(ADMIN, "bankitem", "bitem", "addbank"),
            named(ADMIN, "fillbank"),
            named(ADMIN, "unfillbank"),
            named(ADMIN, "quickauction"),
            named(ADMIN, "quickbank"),
            named(ADMIN, "beastmode"),
            named(ADMIN, "heal"),
            named(ADMIN, "recharge", "healprayer", "healp"),
            named(ADMIN, "hp", "sethp", "hits", "sethits"),
            named(ADMIN, "prayer", "setprayer"),
            named(ADMIN, "kill"),
            named(ADMIN, "damage", "dmg"),
            named(ADMIN, "wipeinventory", "wipeinv"),
            named(ADMIN, "wipebank"),
            named(ADMIN, "massitem"),
            named(ADMIN, "massnpc"),
            named(ADMIN, "playertalk"),
            named(ADMIN, "smitenpc", "damagenpc", "dmgnpc"),
            named(ADMIN, "npcevent"),
            named(ADMIN, "chickenevent"),
            named(ADMIN, "stopnpcevent", "cancelnpcevent", "stopchickenevent"),
            named(ADMIN, "getnpcevent", "checknpcevent"),
            named(ADMIN, "wildrule"),
            named(ADMIN, "freezexp", "freezeexp", "freezeexperience"),
            named(ADMIN, "shootme"),
            named(ADMIN, "npcrangeevent"),
            named(ADMIN, "npcfightevent"),
            named(ADMIN, "npcrangedlvl"),
            named(ADMIN, "getnpcstats"),
            named(ADMIN, "strpotnpc"),
            named(ADMIN, "combatstylenpc"),
            named(ADMIN, "combatstyle"),
            named(ADMIN, "setnpcstats"),
            named(ADMIN, "skull", "unskull", "rskull"),
            named(ADMIN, "npcrangeevent2"),
            named(ADMIN, "ip"),
            named(ADMIN, "yoptin"),
            named(ADMIN, "spawnnpc"),
            named(ADMIN, "winterholidayevent", "toggleholiday"),
            named(ADMIN, "santaclausiscomingtotown"),
            named(ADMIN, "resetevent"),
            named(ADMIN, "stopresetevent", "cancelresetevent"),
            named(ADMIN, "givemodtools"),
            named(ADMIN, "givetools"),
            named(ADMIN, "lemons", "lemon"),
            named(ADMIN, "setmaxplayersperip", "smppi"),
            named(ADMIN, "setmaxconnectionsperip", "smcpi"),
            named(ADMIN, "setmaxconnectionspersecond", "smcps"),
            named(ADMIN, "stockgroup"),
            named(ADMIN, "setpidshuffleinterval"),
            named(ADMIN, "unhash"),
            named(ADMIN, "hash"),
            named(ADMIN, "setglobalcooldown"),
            named(ADMIN, "setgloballevelreq"),
            named(ADMIN, "xpstat", "xpstats", "setxpstat", "setxpstats", "setxp"),
            named(ADMIN, "stat", "stats", "setstat", "setstats"),
            named(ADMIN, "reloadworld", "reloadland"),
            named(ADMIN, "copypassword", "copypass", "copypw"),
            named(ADMIN, "setdowntimereportmillis", "sddrmdbr"),
            named(ADMIN, "setmonitortimeoutmillis", "smtm"),
            named(ADMIN, "sqlerrorreportingtest"),
            named(ADMIN, "setmonitorip", "mip", "smip", "monitorip"),
            named(ADMIN, "setmonitorautomaticshutdown", "mas", "smas", "monitorautomaticshutdown"),
            named(EVENT, "teleport", "tp", "tele", "town", "goto", "tpto", "teleportto", "tpat"),
            named(EVENT, "rftele", "rtele", "ftele"),
            named(EVENT, "return"),
            named(EVENT, "blink"),
            named(EVENT, "invisible", "invis"),
            named(EVENT, "norender", "renderself"),
            named(EVENT, "invulnerable", "invul"),
            named(EVENT, "seers", "toggleseers", "partyhall", "togglepartyhall"),
            named(EVENT, "eventchest"),
            named(EVENT, "stoppvpevent"),
            named(EVENT, "setpvpevent", "startpvpevent"),
            named(EVENT, "setgroup", "setrank", "group", "rank"),
            named(EVENT, "bank", "quickbank"),
            named(EVENT, "currentstat", "currentstats", "setcurrentstat", "setcurrentstats", "curstat", "curstats", "setcurstat", "setcurstats"),
            named(EVENT, "possess", "pos", "pr", "possessrandom", "possessnext", "pn"),
            named(EVENT, "possessnpc", "pnpc", "posnpc"),
            named(EVENT, "lain", "leapaboutinstantnavigator", "hellonavi", "becomelain", "navi"),
            named(EVENT, "npctalk", "npcsay"),
            named(EVENT, "setpidless", "setpidlesscatching"),
            named(EVENT, "groupteleport", "grouptele", "grouptp", "groupteleportto", "groupteleto", "grouptpto"),
            named(EVENT, "returngroup"),
            named(EVENT, "shufflepid", "pidshuffle"),
            named(EVENT, "npckills"),
            named(EVENT, "reset"),
            named(EVENT, "weird", "weirdplayer", "stay"),
            named(DEV, "createnpc", "radiusnpc", "cnpc", "cpc"),
            named(DEV, "removenpc", "rpc", "rnpc"),
            named(DEV, "removescenery", "removeobject", "robject", "rscenery"),
            named(DEV, "createscenery", "createobject", "cobject", "addobject", "aobject", "cscenery", "addscenery", "ascenery"),
            named(DEV, "createboundary", "createwallobject", "cwallobject", "addwallobject", "awallobject", "cboundary", "addboundary", "aboundary"),
            named(DEV, "rotatescenery", "rotateobject"),
            named(DEV, "tile"),
            named(DEV, "debugregion"),
            named(DEV, "coords"),
            named(DEV, "serverstats"),
            named(DEV, "error"),
            named(DEV, "droptest"),
            named(DEV, "fishingrate"),
            named(DEV, "setcombatstyle"),
            named(DEV, "protodarts"),
            named(DEV, "lograte"),
            named(DEV, "points"),
            named(DEV, "sound"),
            named(DEV, "cyclescenery"),
            named(DEV, "cycleclothing"),
            named(DEV, "abort"),
            named(DEV, "getappearance"),
            named(DEV, "boundarydemo"),
            named(DEV, "scenerydemo"),
            named(DEV, "filtertest")
    );

    private static Branch named(String plugin, String key, String... aliases) {
        List<String> names = new ArrayList<>(List.of(key));
        names.addAll(List.of(aliases));
        return new Branch(plugin, key, List.copyOf(names), false);
    }

    private static Branch prefix(String plugin, String key) {
        return new Branch(plugin, key, List.of(key), true);
    }

    /** Every command's key name, in the table's order. */
    public static final Set<String> KEYS;
    /** Each alias, to its command's key name. */
    private static final Map<String, String> ALIASES;
    /** Per plugin's upstream class name, each name it takes to its key. */
    private static final Map<String, Map<String, String>> NAMED = new HashMap<>();
    /** Per plugin's upstream class name, its prefix branches. */
    private static final Map<String, List<Branch>> PREFIXED = new HashMap<>();

    static {
        Set<String> keys = new LinkedHashSet<>();
        Map<String, String> aliases = new TreeMap<>();
        for (Branch b : BRANCHES) {
            keys.add(b.key());
        }
        for (Branch b : BRANCHES) {
            if (b.prefix()) {
                PREFIXED.computeIfAbsent(PLUGINS + b.plugin(), k -> new ArrayList<>()).add(b);
            } else {
                Map<String, String> named = NAMED.computeIfAbsent(PLUGINS + b.plugin(), k -> new HashMap<>());
                for (String n : b.names()) {
                    if (named.putIfAbsent(n, b.key()) != null) {
                        throw new IllegalStateException(b.plugin() + " takes ::" + n + " twice");
                    }
                }
            }
            for (String n : b.names()) {
                if (!keys.contains(n)) {
                    aliases.put(n, b.key());
                }
            }
        }
        KEYS = Collections.unmodifiableSet(keys);
        ALIASES = Collections.unmodifiableMap(aliases);
    }

    /** Every command on, and the auction house's staff delete: upstream's. */
    public static final StaffCommands ALL_ON = new StaffCommands(Set.of(), true, Set.of());

    private final Set<String> off;
    private final boolean auctionDelete;
    private final Set<String> itemsOff;

    private StaffCommands(Set<String> off, boolean auctionDelete, Set<String> itemsOff) {
        this.itemsOff = Collections.unmodifiableSet(new TreeSet<>(itemsOff));
        this.off = Collections.unmodifiableSet(new TreeSet<>(off));
        this.auctionDelete = auctionDelete;
    }

    /**
     * The switches {@code raw} sets.
     *
     * @throws ConfigException naming every key that names no command or an alias, and every value not on or off
     */
    public static StaffCommands read(ConfSettings raw) {
        Set<String> off = new TreeSet<>();
        List<String> refused = new ArrayList<>();
        for (Map.Entry<String, String> e : new TreeMap<>(raw.values()).entrySet()) {
            String key = e.getKey();
            if (!key.startsWith(PREFIX)) {
                continue;
            }
            String name = key.substring(PREFIX.length());
            Boolean on = onOff(e.getValue());
            if (!KEYS.contains(name)) {
                String lower = name.toLowerCase(Locale.ROOT);
                String alias = ALIASES.get(lower);
                refused.add(key + " names " + (alias != null ? "::" + lower + ", an alias of ::" + alias + ": the key is " + PREFIX + alias
                        : KEYS.contains(lower) ? "a command in capitals: the key is " + PREFIX + lower : "no staff command"));
            } else if (on == null) {
                refused.add(key + " is on or off, not " + e.getValue());
            } else if (!on) {
                off.add(name);
            }
        }
        Set<String> itemsOff = new TreeSet<>();
        for (Map.Entry<String, String> e : new TreeMap<>(raw.values()).entrySet()) {
            if (!e.getKey().startsWith(ITEM_PREFIX)) {
                continue;
            }
            String name = e.getKey().substring(ITEM_PREFIX.length());
            Boolean on = onOff(e.getValue());
            if (!ITEMS.contains(name)) {
                refused.add(e.getKey() + " names no staff item, which are " + String.join(", ", new TreeSet<>(ITEMS)));
            } else if (on == null) {
                refused.add(e.getKey() + " is on or off, not " + e.getValue());
            } else if (!on) {
                itemsOff.add(name);
            }
        }
        boolean auctionDelete = true;
        String auction = raw.values().get(AUCTION_DELETE);
        if (auction != null) {
            Boolean on = onOff(auction);
            if (on == null) {
                refused.add(AUCTION_DELETE + " is on or off, not " + auction);
            } else {
                auctionDelete = on;
            }
        }
        if (!refused.isEmpty()) {
            throw new ConfigException(String.join("; ", refused) + " (docs/deploy.md, Staff commands)");
        }
        return new StaffCommands(off, auctionDelete, itemsOff);
    }

    private static Boolean onOff(String value) {
        return switch (value.strip().toLowerCase(Locale.ROOT)) {
            case "on" -> true;
            case "off" -> false;
            default -> null;
        };
    }

    /**
     * The key of the branch of {@code plugin} that takes {@code command}, or null for a name it has no branch for.
     *
     * @param plugin the plugin's upstream class name
     * @param command the command as the trigger gives it, lower-case
     */
    public static String keyOf(String plugin, String command) {
        Map<String, String> named = NAMED.get(plugin);
        if (named == null) {
            return null;
        }
        String key = named.get(command);
        if (key != null) {
            return key;
        }
        for (Branch b : PREFIXED.getOrDefault(plugin, List.of())) {
            for (String n : b.names()) {
                if (command.startsWith(n)) {
                    return b.key();
                }
            }
        }
        return null;
    }

    /**
     * Whether a player of {@code group} passes the rank test of {@code plugin}, a staff plugin's upstream class name:
     * {@code isPlayerMod}, {@code isMod}, {@code isSuperMod}, {@code isAdmin}, {@code isEvent} or {@code isDev} (Player.java:1998-2020;
     * PlayerModerator.java:40-42, Moderator.java:49-51, SuperModerator.java:37-39, Admins.java:86-88, Event.java:124-126,
     * Development.java:40-42).
     */
    public static boolean reaches(String plugin, int group) {
        boolean admin = group == 0 || group == 1;
        boolean superMod = admin || group == 2;
        boolean mod = superMod || group == 3;
        boolean dev = admin || group == 5;
        return switch (plugin.substring(plugin.lastIndexOf('.') + 1)) {
            case PLAYER_MOD -> mod || group == 8;
            case MOD -> mod;
            case SUPER_MOD -> superMod;
            case ADMIN -> admin;
            case EVENT -> mod || dev || group == 7;
            case DEV -> dev;
            default -> false;
        };
    }

    /**
     * The commands that ask the staff capability the website asks for the same action ({@link StaffRules}), in place of
     * their plugin's rank test, by key; each default is that test's least group, so with no {@code staff_rules} row every
     * command runs for the groups its plugin's test lets through. A {@code staff_rules} row moves the command with the
     * website's button, a deliberate deviation (design §2, D-staff-rules-in-game). Every other branch keeps its
     * plugin's test.
     */
    public static final Map<String, StaffRules.Capability> CAPABILITIES = Map.ofEntries(
            Map.entry("ban", StaffRules.Capability.BAN),
            Map.entry("unban", StaffRules.Capability.BAN),
            Map.entry("mute", StaffRules.Capability.MUTE),
            Map.entry("unmute", StaffRules.Capability.MUTE),
            Map.entry("gmute", StaffRules.Capability.MUTE),
            Map.entry("ungmute", StaffRules.Capability.MUTE),
            Map.entry("muteall", StaffRules.Capability.MUTE),
            Map.entry("unmuteall", StaffRules.Capability.MUTE),
            Map.entry("kick", StaffRules.Capability.KICK),
            Map.entry("banall", StaffRules.Capability.BAN_RELATED),
            Map.entry("unbanall", StaffRules.Capability.BAN_RELATED),
            Map.entry("ipban", StaffRules.Capability.IP_SANCTIONS),
            Map.entry("ipmute", StaffRules.Capability.IP_SANCTIONS),
            Map.entry("viewipbans", StaffRules.Capability.IP_SANCTIONS),
            Map.entry("viewipmutes", StaffRules.Capability.IP_SANCTIONS),
            Map.entry("syncipbans", StaffRules.Capability.IP_SANCTIONS),
            Map.entry("syncipmutes", StaffRules.Capability.IP_SANCTIONS),
            Map.entry("addbadword", StaffRules.Capability.MANAGE_FILTER),
            Map.entry("removebadword", StaffRules.Capability.MANAGE_FILTER),
            Map.entry("addgoodword", StaffRules.Capability.MANAGE_FILTER),
            Map.entry("removegoodword", StaffRules.Capability.MANAGE_FILTER),
            Map.entry("addalertword", StaffRules.Capability.MANAGE_FILTER),
            Map.entry("removealertword", StaffRules.Capability.MANAGE_FILTER));

    /** {@code ::setgroup}'s key: its change of a group asks {@link StaffRules.Capability#MANAGE_RANKS} (Event.java:1004-1007). */
    public static final String SETGROUP = "setgroup";

    /**
     * The capability {@code plugin}'s branch for {@code command} asks in place of the plugin's rank test, or null for one
     * that keeps it: a branch of {@link #CAPABILITIES} in the plugin that is its home ({@link #home}).
     */
    public static StaffRules.Capability capability(String plugin, String command) {
        String key = keyOf(plugin, command);
        StaffRules.Capability c = key == null ? null : CAPABILITIES.get(key);
        return c != null && home(key).equals(plugin) ? c : null;
    }

    /**
     * Whether a player of {@code group} passes the test of {@code plugin}'s branch for {@code command}, given {@code args}
     * words after it: the capability's ({@link #capability}) under {@code rules}; for {@code ::setgroup} with a group
     * given, {@code upstream} or {@link StaffRules.Capability#MANAGE_RANKS}, which the branch then asks itself; else
     * {@code upstream}, the plugin's own test. A deliberate deviation (design §2, D-staff-rules-in-game).
     */
    public static boolean reaches(StaffRules rules, String plugin, String command, int args, int group, boolean upstream) {
        StaffRules.Capability c = capability(plugin, command);
        if (c != null) {
            return rules.allows(group, c);
        }
        if (args >= 2 && SETGROUP.equals(keyOf(plugin, command)) && home(SETGROUP).equals(plugin)) {
            return upstream || rules.allows(group, StaffRules.Capability.MANAGE_RANKS);
        }
        return upstream;
    }

    /**
     * Whether {@code command}, given {@code args} words after it, is a staff command a player of {@code group} reaches
     * under {@code rules}: a branch of a staff plugin whose test ({@link #reaches(StaffRules, String, String, int, int, boolean)})
     * the player passes.
     */
    public static boolean reached(StaffRules rules, int group, String command, int args) {
        for (String plugin : NAMED.keySet()) {
            if (keyOf(plugin, command) != null && reaches(rules, plugin, command, args, group, reaches(plugin, group))) {
                return true;
            }
        }
        return false;
    }

    /** The upstream class name of the plugin whose branch is {@code key}'s first in {@link #BRANCHES}: the command's own. */
    public static String home(String key) {
        for (Branch b : BRANCHES) {
            if (b.key().equals(key)) {
                return PLUGINS + b.plugin();
            }
        }
        throw new IllegalArgumentException("no staff command " + key);
    }

    /** The key that turns {@code plugin}'s branch for {@code command} off, or null when that branch runs. */
    public String off(String plugin, String command) {
        if (off.isEmpty()) {
            return null;
        }
        String key = keyOf(plugin, command);
        return key != null && off.contains(key) ? key : null;
    }

    /** The commands turned off, by key name, sorted. */
    public Set<String> offKeys() {
        return off;
    }

    /** {@code staff_auction_delete}: whether the auction house's staff delete runs. */
    public boolean auctionDelete() {
        return auctionDelete;
    }

    /** {@code staff_item_<item>}: whether the staff item's power runs. */
    public boolean itemOn(String item) {
        if (!ITEMS.contains(item)) {
            throw new IllegalArgumentException("no staff item " + item);
        }
        return !itemsOff.contains(item);
    }

    /** The staff items turned off, sorted. */
    public Set<String> itemsOff() {
        return itemsOff;
    }

    /** The boot's line of what is off. */
    public String describe() {
        return "staff commands off: " + (off.isEmpty() ? "none" : "::" + String.join(", ::", off))
                + (auctionDelete ? "" : "; the auction house's staff delete off")
                + (itemsOff.isEmpty() ? "" : "; staff items off: " + String.join(", ", itemsOff));
    }
}
