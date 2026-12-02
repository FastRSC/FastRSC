package fastrsc.content.api;

import fastrsc.server.Settings;
import fastrsc.world.config.ServerConfig;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * Upstream's {@code ServerConfiguration}, as content reads it: public fields under upstream's names.
 * Each is filled from the world's {@link ServerConfig}, whose components are named after upstream's
 * fields ({@code wantEquipmentTab} is {@code WANT_EQUIPMENT_TAB}); a field upstream never reads from a
 * key keeps its initialiser (ServerConfiguration.java:22-363). A field nothing fills fails the boot,
 * so none is read at Java's default.
 */
public final class ServerConfiguration {

    public int GAME_TICK;
    public int VIEW_DISTANCE;
    public int MAX_PLAYERS;
    public boolean MEMBER_WORLD;
    public int RESTRICT_ITEM_ID;
    public boolean SHORT_MAX_STACKS;
    public boolean MEAT_HEAL_LEVEL_DEPENDENT;
    public boolean SPINACH_ROLL_BOOSTS;
    public boolean WANT_CUSTOM_SPRITES;
    public boolean BATCH_PROGRESSION;
    public boolean MESSAGE_FULL_INVENTORY;
    public boolean IMPROVED_ITEM_OBJECT_NAMES;
    public boolean WANT_EQUIPMENT_TAB;
    public boolean WANT_OPENPK_POINTS;
    public boolean WANT_PARTIES;
    public boolean DEATH_ISLAND;
    public boolean MICE_TO_MEET_YOU_EVENT;
    public boolean HEALSTAT_ON_CURRENT_STAT;
    public boolean WANT_CUSTOM_RANK_DISPLAY;
    public boolean NO_LEVEL_REQUIREMENT_WIELD;
    public boolean STRICT_CHECK_ALL;
    public boolean STRICT_PDART_CHECK;
    public boolean STRICT_PKNIFE_CHECK;
    public boolean STRICT_PSPEAR_CHECK;

    /** Fields with an initialiser upstream, which no key sets, and those set here by hand. */
    private static final Set<String> INITIALISED = Set.of("MESSAGE_PREFIX", "BAD_SYNTAX_PREFIX", "GLOBAL_RULES", "DEBUG");

    private final int durationTick;

    private final int rockRespawnPercent;

    private final int respawnPopulation;

    public ServerConfiguration(ServerConfig c, Settings settings) {
        durationTick = settings.durationTick();
        rockRespawnPercent = settings.rockRespawnPercent();
        respawnPopulation = settings.respawnPopulation();
        MESSAGE_PREFIX = "@gre@System message:@whi@ ";
        BAD_SYNTAX_PREFIX = MESSAGE_PREFIX + " Invalid Syntax: ::";
        // ServerConfiguration.java:593-595, 862-885: the file's lines while the agreement is on, else null.
        GLOBAL_RULES = c.custom().wantGlobalRulesAgreement() ? c.custom().globalRules().toArray(new String[0]) : null;
        Map<String, Object> values = new HashMap<>();
        collect(c, values);
        values.put(normal("LOCKSTEP"), settings.lockstep());
        List<String> unfilled = new ArrayList<>();
        for (Field f : ServerConfiguration.class.getFields()) {
            if (Modifier.isStatic(f.getModifiers()) || INITIALISED.contains(f.getName())) {
                continue;
            }
            Object v = values.get(normal(f.getName()));
            try {
                if (v == null || !assignable(f.getType(), v)) {
                    unfilled.add(f.getName());
                } else {
                    f.set(this, v);
                }
            } catch (IllegalAccessException e) {
                throw new IllegalStateException(e);
            }
        }
        if (!unfilled.isEmpty()) {
            throw new UnsupportedOperationException("config fields with no value in ServerConfig: " + unfilled);
        }
    }

    private static String normal(String name) {
        return name.replace("_", "").toLowerCase(Locale.ROOT);
    }

    private static void collect(Record r, Map<String, Object> out) {
        for (RecordComponent rc : r.getClass().getRecordComponents()) {
            Object v;
            try {
                v = rc.getAccessor().invoke(r);
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
            if (v instanceof Record nested) {
                collect(nested, out);
            } else {
                out.put(normal(rc.getName()), v);
            }
        }
    }

    private static boolean assignable(Class<?> field, Object v) {
        if (field.isPrimitive()) {
            return switch (field.getName()) {
                case "int" -> v instanceof Integer;
                case "long" -> v instanceof Long || v instanceof Integer;
                case "double" -> v instanceof Double;
                case "boolean" -> v instanceof Boolean;
                default -> false;
            };
        }
        return field.isInstance(v);
    }

    /** Reference ServerConfiguration.java:58-60: upstream's 640 ms waits on the duration tick's scale. */
    public long scaledGameMs(long defaultTickMs) {
        return defaultTickMs * GAME_TICK / durationTick;
    }

    /** Jagex's tick, 640 ms. */
    public static final int JAGEX_TICK = 640;

    /** {@code rock_respawn_percent}: the share of its time, in percent, an emptied rock stays empty (Settings). */
    public int rockRespawnPercent() {
        return rockRespawnPercent;
    }

    /** {@code respawn_population}: the population that would cut an emptied rock's Jagex ticks to none, 0 for no cut (Settings). */
    public int respawnPopulation() {
        return respawnPopulation;
    }

    /** Whether the world's durations are on Jagex's tick: its duration tick, the game tick unless a test scales it, is 640 ms. */
    public boolean onJagexTick() {
        return durationTick == JAGEX_TICK;
    }

    public String MESSAGE_PREFIX;

    public String BAD_SYNTAX_PREFIX;

    public int MAX_PLAYERS_PER_IP;

    public boolean LOCKSTEP;

    public boolean WANT_FEATURE_WEBSOCKETS;

    public String SSL_SERVER_CERT_PATH;

    public String SSL_SERVER_KEY_PATH;

    public String SERVER_NAME;

    public int PLAYER_LEVEL_LIMIT;

    public boolean WANT_EXPERIENCE_CAP;

    public int EXPERIENCE_LIMIT;

    public int MAX_CONNECTIONS_PER_IP;

    public int MAX_CONNECTIONS_PER_SECOND;

    public boolean WANT_CLANS;

    public boolean SHOW_TUTORIAL_SKIP_OPTION;
    public boolean SKIP_TUTORIAL_GIVES_ITEMS;

    public boolean WANT_GLOBAL_CHAT;

    public boolean WANT_GLOBAL_FRIEND;

    public boolean WANT_GLOBAL_RULES_AGREEMENT;

    public String[] GLOBAL_RULES;

    public int GLOBAL_MESSAGE_COOLDOWN;

    public int GLOBAL_MESSAGE_TOTAL_LEVEL_REQ;

    public int GLOBAL_MESSAGE_READING_TOTAL_LEVEL_REQ;

    public boolean WANT_CUSTOM_BANKS;

    public boolean WANT_BANK_PINS;

    public boolean TOLERATE_BANK_PINS;

    public boolean WANT_BANK_NOTES;

    public boolean WANT_WOODCUTTING_GUILD;

    public boolean NPC_KILL_LIST;

    public boolean NPC_KILL_LIST_LOOKUP_ONLY;

    public boolean NPC_KILL_MESSAGES;

    public boolean RIGHT_CLICK_BANK;

    public boolean RIGHT_CLICK_TRADE;

    public boolean WANT_FATIGUE;

    public int STOP_SKILLING_FATIGUED;

    public boolean WANT_CUSTOM_LANDSCAPE;

    public boolean PLAYER_COMMANDS;

    public boolean WANT_CUSTOM_QUESTS;

    public boolean FISHING_SPOTS_DEPLETABLE;

    public boolean WANT_BETTER_JEWELRY_CRAFTING;

    public boolean FASTER_YOHNUS;

    public boolean WANT_DISCORD_MONITORING_UPDATES;
    public String DISCORD_AUCTION_WEBHOOK_URL;
    public String DISCORD_STAFF_COMMANDS_WEBHOOK_URL;
    public String DISCORD_MONITORING_WEBHOOK_URL;
    public String DISCORD_REPORT_ABUSE_WEBHOOK_URL;
    public String DISCORD_NAUGHTY_WORDS_WEBHOOK_URL;
    public String DISCORD_GENERAL_WEBHOOK_URL;
    public String DISCORD_DOWNTIME_REPORT_WEBHOOK_URL;

    public boolean WANT_DISCORD_GENERAL_LOGGING;

    public boolean WANT_DISCORD_BOT;
    public boolean WANT_DISCORD_AUCTION_UPDATES;
    public boolean WANT_DISCORD_REPORT_ABUSE_UPDATES;
    public boolean WANT_DISCORD_STAFF_COMMANDS;
    public boolean WANT_DISCORD_NAUGHTY_WORDS_UPDATES;
    public boolean WANT_DISCORD_DOWNTIME_REPORTS;

    public boolean MONITOR_AUTOMATIC_SHUTDOWN;

    public String MONITOR_IP;

    public int MONITOR_IP_TIMEOUT;

    public long DISCORD_DOWNTIME_REPORTS_MILLISECONDS_DOWN_BEFORE_REPORT;

    public boolean WANT_COMBAT_ODYSSEY;

    public int RESTRICT_SCENERY_ID;

    public boolean WANT_APOTHECARY_QOL;

    public boolean PRIDE_MONTH;

    public boolean A_LUMBRIDGE_CAROL;

    public boolean ARMY_OF_OBSCURITY;

    public int BASED_MAP_DATA;

    public boolean GATHER_TOOL_ON_SCENERY;

    public boolean INFLUENCE_INSTEAD_QP;

    public boolean USES_PK_MODE;

    public boolean SCALED_WOODCUT_XP;

    public boolean DIVIDED_GOOD_EVIL;

    public boolean OLD_QUEST_MECHANICS;

    public boolean SHARED_GATHERING_RESOURCES;

    public boolean PIDLESS_CATCHING;

    public int BABY_MODE_LEVEL_THRESHOLD;

    public boolean SHUFFLE_PID_ORDER;

    public int SHUFFLE_PID_ORDER_INTERVAL;

    public int SUMMON_ALL_PLAYER_LIMIT;

    public boolean SERVER_SIDED_WORD_FILTERING;
    public boolean SERVER_SIDED_WORD_SPACE_FILTERING;

    public boolean A_BONE_TO_PICK;

    public boolean SPAWN_AUCTION_NPCS;

    public boolean SPAWN_IRON_MAN_NPCS;

    public boolean WANT_SKILL_MENUS;

    public boolean WANT_MISSING_GUILD_GREETINGS;

    public boolean WANT_CERTER_BANK_EXCHANGE;

    public boolean LOOTED_CHESTS_STUCK;

    public boolean WANT_RUNECRAFT;

    public int OPENPK_POINTS_TO_GP_RATIO;

    public int RESPAWN_LOCATION_X;

    public int RESPAWN_LOCATION_Y;

    public boolean MINING_ROCKS_EXTENDED;

    public boolean WANT_LEFTCLICK_WEBS;

    public boolean LOOSE_SHALLOW_WATER_CHECK;

    public boolean FEATURES_SLEEP;

    public boolean WANT_GIANNE_BADGE;

    public boolean WANT_BLURBERRY_BADGE;

    public boolean WANT_EXTENDED_CATS_BEHAVIOR;

    public boolean WANT_BARTER_WORMBRAINS;

    public boolean LOCKED_POST_QUEST_REGIONS_ACCESSIBLE;

    public boolean CAN_RETRIEVE_POST_QUEST_ITEMS;

    public boolean WANT_FIXED_BROKEN_MECHANICS;

    public boolean WANT_CHAIN_LEGS;

    public boolean ESTERS_BUNNIES_EVENT;

    public boolean ESTERS_BUNNIES_STINGY_DUCK;

    public int BASED_CONFIG_DATA;

    public boolean COIN_BANK;

    public boolean LACKS_PRAYERS;

    public boolean CAN_PROSPECT_FAIL;

    public boolean SANTA_GIVES_PRESENTS;

    public boolean WANT_CORRECTED_SKILLING_XP;

    public boolean VALUABLE_DROP_MESSAGES;

    public double VALUABLE_DROP_RATIO;

    public boolean VALUABLE_DROP_EXTRAS;

    public java.util.List<String> valuableDrops;

    public int PLAYER_BLOCKING;

    /** ServerConfiguration.java:22: no key sets it. */
    public boolean DEBUG = false;

    public boolean CUSTOM_IMPROVEMENTS;

    public boolean CUSTOM_FIREMAKING;

    public boolean WANT_DECANTING;

    public boolean WANT_PETS;

    public boolean CRYSTAL_KEY_GIVES_XP;

    public boolean WANT_HARVESTING;

    public boolean WANT_CUSTOM_LEATHER;

    public boolean MORE_SHAFTS_PER_BETTER_LOG;

    public boolean CAN_USE_CRACKER_ON_SELF;

    public int RING_OF_RECOIL_LIMIT;

    public int RING_OF_FORGING_USES;

    public int DWARVEN_RING_USES;

    public int DWARVEN_RING_BONUS;

    public boolean CAN_FEATURE_MEMBS;

    public boolean OLD_PRAY_XP;

    public boolean WAIT_TO_REBOOST;

    public boolean FERMENTED_WINE;

    public boolean HAS_PLAYER_OWNED_HOUSES;

    public boolean OLD_SKILL_DEFS;

    public boolean LACKS_GOLD_SMITHING;

    public boolean CANT_DYE_CAPES;
}
