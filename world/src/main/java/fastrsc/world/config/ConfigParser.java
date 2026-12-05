package fastrsc.world.config;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/**
 * {@code ServerConfiguration.initConfig} over {@link ConfSettings}: the same keys in the same order,
 * with the same defaults and the same failures.
 *
 * <p>A key that is present must parse, or upstream terminates the server with the message
 * {@link ConfigException} carries ({@code ServerConfiguration.java:797-849}); since keys are read in
 * upstream's order, the first malformed one is the one reported.
 * <ul>
 *   <li>An int is {@code Integer.parseInt} of the trimmed value: no decimals, no hex, a leading
 *       {@code +} allowed, an empty value fatal.</li>
 *   <li>A double is {@code Double.parseDouble}: {@code 1e3}, {@code NaN} and {@code 2f} all pass.</li>
 *   <li>A boolean is {@code true} or {@code false} in any case; anything else is fatal.</li>
 *   <li>A string is taken as it is, {@code "null"} included.</li>
 * </ul>
 */
public final class ConfigParser {

    /** {@code EntityList.DEFAULT_CAPACITY}, upstream's default for {@code max_players}. */
    static final int DEFAULT_MAX_PLAYERS = 2000;

    private final ConfSettings settings;
    private final Path dir;

    private ConfigParser(ConfSettings settings, Path dir) {
        this.settings = settings;
        this.dir = dir;
    }

    /**
     * The config {@code settings} make, with {@code dir} as upstream's working directory (where
     * {@code globalrules.txt} is read from) and {@code configFile} as the name the settings came from.
     */
    public static ServerConfig parse(ConfSettings settings, Path dir, String configFile) {
        ConfigParser p = new ConfigParser(settings, dir);
        return new ServerConfig(configFile, p.database(), p.game(), p.client(), p.retro(), p.custom(), p.party(),
                p.discord(), p.bank(), p.kills(), p.checks(), p.events());
    }

    private ServerConfig.Database database() {
        DatabaseType dbType = DatabaseType.resolve(readString("db_type").orElse(null));
        String dbName = readString("db_name").orElse("preservation");
        String dbHost = readString("db_host").orElse("localhost:3306");
        String dbUser = readString("db_user").orElse("root");
        String dbPass = readString("db_pass").orElse("root");
        String dbTablePrefix = readString("db_table_prefix").orElse("");
        String sslServerCertPath = readString("ssl_server_cert_path").orElse("");
        String sslServerKeyPath = readString("ssl_server_key_path").orElse("");
        return new ServerConfig.Database(
                dbType,
                dbName,
                dbHost,
                dbUser,
                dbPass,
                dbTablePrefix,
                sslServerCertPath,
                sslServerKeyPath);
    }

    private ServerConfig.Game game() {
        String serverName = readString("server_name").orElse("Runescape");
        String serverNameWelcome = readString("server_name_welcome").orElse("Runescape Classic");
        String welcomeText = readString("welcome_text").orElse("You need a members account to use this server");
        boolean displayLogoSprite = readBool("display_logo_sprite").orElse(true);
        String logoSpriteId = readString("logo_sprite_id").orElse("2010");
        int gameTick = readInt("game_tick").orElse(640);
        int walkingTick = readInt("walking_tick").orElse(640);
        // The confs set milliseconds_between_spells, which nothing reads.
        int millisecondsBetweenCasts = readInt("milliseconds_between_casts").orElse(gameTick * 3 - 20);
        boolean wantCustomWalkSpeed = readBool("want_custom_walking_speed").orElse(false);
        int idleTimer = readInt("idle_timer").orElse(300000);
        int autoSave = readInt("auto_save").orElse(30000);
        int clientVersion = readInt("client_version").orElse(10009);
        boolean enforceCustomClientVersion = readBool("enforce_custom_client_version").orElse(true);
        int serverPort = readInt("server_port").orElse(43594);
        int wsServerPort = readInt("ws_server_port").orElse(43494);
        boolean wantFeatureWebsockets = readBool("want_feature_websockets").orElse(true);
        if (wsServerPort == serverPort) {
            // ServerConfiguration.java:419-425: one port never serves both.
            wantFeatureWebsockets = false;
        }
        int maxConnectionsPerIp = readInt("max_connections_per_ip").orElse(20);
        int maxConnectionsPerSecond = readInt("max_connections_per_second").orElse(20);
        int maxPacketsPerSecond = readInt("max_packets_per_second").orElse(100);
        int maxLoginsPerSecond = readInt("max_logins_per_second").orElse(2);
        int maxLoginsPerServerPerTick = readInt("max_logins_per_server_per_tick").orElse(5);
        int maxPasswordGuessesPerFiveMinutes = readInt("max_password_guesses_per_five_minutes").orElse(10);
        int networkFloodIpBanMinutes = readInt("network_flood_ip_ban_minutes").orElse(5);
        // Read into locals and dropped (ServerConfiguration.java:433-434), so only a malformed value matters.
        readInt("suspicious_player_ip_ban_minutes");
        readString("server_location");
        int maxPlayers = readInt("max_players").orElse(DEFAULT_MAX_PLAYERS);
        int maxPlayersPerIp = readInt("max_players_per_ip").orElse(10);
        int sessionIdSenderTimer = readInt("session_id_sender_timer").orElse(640);
        boolean avatarGenerator = readBool("avatar_generator").orElse(false);
        boolean memberWorld = readBool("member_world").orElse(true);
        boolean wantPcapLogging = readBool("want_pcap_logging").orElse(false);
        boolean wantThreadingBreakPidPriority = readBool("want_threading__break_pid_priority").orElse(false);
        boolean breakNpcLocationCache = readBool("break_npc_location_cache").orElse(false);
        int worldNumber = readInt("world_number").orElse(1);
        int playerLevelLimit = readInt("player_level_limit").orElse(99);
        boolean wantExperienceCap = readBool("want_experience_cap").orElse(false);
        int experienceLimit = readInt("experience_limit").orElse(-1);
        double combatExpRate = readDouble("combat_exp_rate").orElse(1.0);
        double skillingExpRate = readDouble("skilling_exp_rate").orElse(1.0);
        double wildernessBoost = readDouble("wilderness_boost").orElse(0.0);
        double skullBoost = readDouble("skull_boost").orElse(0.0);
        boolean isDoubleExp = readBool("double_exp").orElse(false);
        double npcRespawnMultiplier = readDouble("npc_respawn_multiplier").orElse(1.0);
        boolean wantRegistrationLimit = readBool("want_registration_limit").orElse(false);
        int registrationLimitCount = readInt("registration_limit_count").orElse(2);
        int packetLimit = readInt("packet_limit").orElse(100);
        boolean isLocalhostRestricted = readBool("is_localhost_restricted").orElse(true);
        int globalMessageCooldown = readInt("global_message_cooldown").orElse(0);
        int globalMessageTotalLevelReq = readInt("global_message_total_level_req").orElse(0);
        int globalMessageReadingTotalLevelReq = readInt("global_message_reading_total_level_req").orElse(0);
        // Read into locals and dropped (ServerConfiguration.java:460-461).
        readInt("connection_limit");
        readInt("connection_timeout");
        boolean wantFatigue = readBool("want_fatigue").orElse(true);
        boolean warnExcessiveCaptchaFailure = readBool("warn_excessive_captcha_failure").orElse(true);
        boolean loadPrerenderedSleepwords = readBool("load_prerendered_sleepwords").orElse(true);
        boolean loadSpecialPrerenderedSleepwords = readBool("load_special_prerendered_sleepwords").orElse(true);
        int stopSkillingFatigued = readInt("stop_skilling_fatigued").orElse(1);
        int aggroRange = readInt("aggro_range").orElse(1);
        int characterCreationMode = readInt("character_creation_mode").orElse(0);
        int ringOfRecoilLimit = readInt("ring_of_recoil_limit").orElse(40);
        int ringOfForgingUses = readInt("ring_of_forging_uses").orElse(75);
        int dwarvenRingUses = readInt("dwarven_ring_uses").orElse(29);
        int dwarvenRingBonus = readInt("dwarven_ring_bonus").orElse(3);
        int locationData = readInt("location_data").orElse(0);
        boolean wantFixedBrokenMechanics = readBool("want_fixed_broken_mechanics").orElse(false);
        boolean wantDecoratedModRoom = readBool("want_decorated_mod_room").orElse(false);
        boolean wantAutoServerShutdown = readBool("want_auto_server_shutdown").orElse(false);
        int restartHour = readInt("restart_hour").orElse(7);
        boolean wantResetEvent = readBool("want_reset_event").orElse(false);
        int basedMapData = readInt("based_map_data").orElse(100);
        int basedConfigData = readInt("based_config_data").orElse(85);
        boolean featuresSleep = readBool("features_sleep").orElse(true);
        int restrictItemId = readInt("restrict_item_id").orElse(1289);
        int restrictSceneryId = readInt("restrict_scenery_id").orElse(1188);
        int combatLevelNonMeleeMask = readInt("combat_level_non_melee_mask").orElse(7);
        boolean osrsCombatMelee = readBool("osrs_combat_melee").orElse(false);
        boolean osrsCombatRanged = readBool("osrs_combat_ranged").orElse(false);
        boolean santaGivesPresents = readBool("santa_gives_presents").orElse(false);
        boolean usesRetroStockSensitivity = readBool("uses_retro_stock_sensitivity").orElse(false);
        boolean pidlessCatching = readBool("pidless_catching").orElse(false);
        int pvmCatchingDistance = readInt("pvm_catching_distance").orElse(1);
        int pvpCatchingDistance = readInt("pvp_catching_distance").orElse(1);
        int pvpReattackTimer = readInt("pvp_reattack_timer").orElse(5);
        int maxPvpMeleeAttackDistance = readInt("max_pvp_melee_attack_distance").orElse(2);
        int babyModeLevelThreshold = readInt("baby_mode_level_threshold").orElse(0);
        boolean shufflePidOrder = readBool("shuffle_pid_order").orElse(true);
        int shufflePidOrderInterval = readInt("shuffle_pid_order_interval").orElse(500);
        int spellRangeDistance = readInt("spell_range_distance").orElse(4);
        boolean wantCorrectedSkillingXp = readBool("want_corrected_skilling_xp").orElse(false);
        int summonAllPlayerLimit = readInt("summon_all_player_limit").orElse(15);
        boolean serverSidedWordFiltering = readBool("server_sided_word_filtering").orElse(true);
        boolean serverSidedWordSpaceFiltering = readBool("server_sided_word_space_filtering").orElse(false);
        return new ServerConfig.Game(
                serverName,
                serverNameWelcome,
                welcomeText,
                displayLogoSprite,
                logoSpriteId,
                gameTick,
                walkingTick,
                millisecondsBetweenCasts,
                wantCustomWalkSpeed,
                idleTimer,
                autoSave,
                clientVersion,
                enforceCustomClientVersion,
                serverPort,
                wsServerPort,
                wantFeatureWebsockets,
                maxConnectionsPerIp,
                maxConnectionsPerSecond,
                maxPacketsPerSecond,
                maxLoginsPerSecond,
                maxLoginsPerServerPerTick,
                maxPasswordGuessesPerFiveMinutes,
                networkFloodIpBanMinutes,
                maxPlayers,
                maxPlayersPerIp,
                sessionIdSenderTimer,
                avatarGenerator,
                memberWorld,
                wantPcapLogging,
                wantThreadingBreakPidPriority,
                breakNpcLocationCache,
                worldNumber,
                playerLevelLimit,
                wantExperienceCap,
                experienceLimit,
                combatExpRate,
                skillingExpRate,
                wildernessBoost,
                skullBoost,
                isDoubleExp,
                npcRespawnMultiplier,
                wantRegistrationLimit,
                registrationLimitCount,
                packetLimit,
                isLocalhostRestricted,
                globalMessageCooldown,
                globalMessageTotalLevelReq,
                globalMessageReadingTotalLevelReq,
                wantFatigue,
                warnExcessiveCaptchaFailure,
                loadPrerenderedSleepwords,
                loadSpecialPrerenderedSleepwords,
                stopSkillingFatigued,
                aggroRange,
                characterCreationMode,
                ringOfRecoilLimit,
                ringOfForgingUses,
                dwarvenRingUses,
                dwarvenRingBonus,
                locationData,
                wantFixedBrokenMechanics,
                wantDecoratedModRoom,
                wantAutoServerShutdown,
                restartHour,
                wantResetEvent,
                basedMapData,
                basedConfigData,
                featuresSleep,
                restrictItemId,
                restrictSceneryId,
                combatLevelNonMeleeMask,
                osrsCombatMelee,
                osrsCombatRanged,
                santaGivesPresents,
                usesRetroStockSensitivity,
                pidlessCatching,
                pvmCatchingDistance,
                pvpCatchingDistance,
                pvpReattackTimer,
                maxPvpMeleeAttackDistance,
                babyModeLevelThreshold,
                shufflePidOrder,
                shufflePidOrderInterval,
                spellRangeDistance,
                wantCorrectedSkillingXp,
                summonAllPlayerLimit,
                serverSidedWordFiltering,
                serverSidedWordSpaceFiltering);
    }

    private ServerConfig.Client client() {
        int viewDistance = readInt("view_distance").orElse(2);
        boolean zoomViewToggle = readBool("zoom_view_toggle").orElse(false);
        boolean fogToggle = readBool("fog_toggle").orElse(false);
        boolean groundItemToggle = readBool("ground_item_toggle").orElse(false);
        boolean groundItemNames = readBool("ground_item_names").orElse(false);
        boolean wantNatureRuneProtection = readBool("want_nature_rune_protection").orElse(true);
        boolean menuCombatStyleToggle = readBool("menu_combat_style_toggle").orElse(false);
        boolean fightmodeSelectorToggle = readBool("fightmode_selector_toggle").orElse(false);
        boolean experienceCounterToggle = readBool("experience_counter_toggle").orElse(false);
        boolean experienceDropsToggle = readBool("experience_drops_toggle").orElse(false);
        boolean itemsOnDeathMenu = readBool("items_on_death_menu").orElse(false);
        boolean showRoofToggle = readBool("show_roof_toggle").orElse(false);
        boolean showUndergroundFlickerToggle = readBool("show_underground_flicker_toggle").orElse(false);
        boolean wantSkillMenus = readBool("want_skill_menus").orElse(false);
        boolean wantQuestMenus = readBool("want_quest_menus").orElse(false);
        boolean wantQuestStartedIndicator = readBool("want_quest_started_indicator").orElse(false);
        boolean wantHideIp = readBool("want_hide_ip").orElse(false);
        boolean wantRemember = readBool("want_remember").orElse(false);
        int fps = readInt("client_fps").orElse(50);
        boolean wantEmail = readBool("want_email").orElse(false);
        boolean allowResize = readBool("allow_resize").orElse(false);
        boolean lenientContactDetails = readBool("lenient_contact_details").orElse(false);
        boolean charNameCanContainMod = readBool("char_name_can_contain_mod").orElse(false);
        boolean charNameCanEqualGlobal = readBool("char_name_can_equal_global").orElse(false);
        boolean disableMinimapRotation = readBool("disable_minimap_rotation").orElse(true);
        boolean allowBeardedLadies = readBool("allow_bearded_ladies").orElse(false);
        boolean wantBuggedClawsXp = readBool("want_bugged_claws_xp").orElse(true);
        boolean healstatOnCurrentStat = readBool("healstat_on_current_stat").orElse(false);
        boolean npcKillCounters = readBool("npc_kill_counters").orElse(false);
        return new ServerConfig.Client(
                viewDistance,
                zoomViewToggle,
                fogToggle,
                groundItemToggle,
                groundItemNames,
                wantNatureRuneProtection,
                menuCombatStyleToggle,
                fightmodeSelectorToggle,
                experienceCounterToggle,
                experienceDropsToggle,
                itemsOnDeathMenu,
                showRoofToggle,
                showUndergroundFlickerToggle,
                wantSkillMenus,
                wantQuestMenus,
                wantQuestStartedIndicator,
                wantHideIp,
                wantRemember,
                fps,
                wantEmail,
                allowResize,
                lenientContactDetails,
                charNameCanContainMod,
                charNameCanEqualGlobal,
                disableMinimapRotation,
                allowBeardedLadies,
                wantBuggedClawsXp,
                healstatOnCurrentStat,
                npcKillCounters);
    }

    private ServerConfig.Retro retro() {
        boolean gatherToolOnScenery = readBool("gather_tool_on_scenery").orElse(false);
        boolean coinBank = readBool("coin_bank").orElse(false);
        boolean influenceInsteadQp = readBool("influence_instead_qp").orElse(false);
        boolean usesClasses = readBool("uses_classes").orElse(false);
        boolean usesPkMode = readBool("uses_pk_mode").orElse(false);
        boolean arriveLumbridge = readBool("arrive_lumbridge").orElse(false);
        boolean scaledWoodcutXp = readBool("scaled_woodcut_xp").orElse(false);
        boolean oldPrayXp = readBool("old_pray_xp").orElse(false);
        boolean dividedGoodEvil = readBool("divided_good_evil").orElse(false);
        boolean lacksPrayers = readBool("lacks_prayers").orElse(false);
        boolean hasFearSpell = readBool("has_fear_spell").orElse(false);
        boolean waitToReboost = readBool("wait_to_reboost").orElse(false);
        boolean noLevelRequirementWield = readBool("no_level_requirement_wield").orElse(false);
        boolean fermentedWine = readBool("fermented_wine").orElse(false);
        boolean oldQuestMechanics = readBool("old_quest_mechanics").orElse(false);
        boolean canInfluenceNpcs = readBool("can_influence_npcs").orElse(false);
        boolean noConfirmTrades = readBool("no_confirm_trades").orElse(false);
        boolean shortMaxStacks = readBool("short_max_stacks").orElse(false);
        boolean blockUseMagicInCombat = readBool("block_use_magic_in_combat").orElse(false);
        boolean rapidCastSpells = readBool("rapid_cast_spells").orElse(false);
        boolean meatHealLevelDependent = readBool("meat_heal_level_dependent").orElse(false);
        boolean onlyRegularBones = readBool("only_regular_bones").orElse(false);
        boolean sharedGatheringResources = readBool("shared_gathering_resources").orElse(false);
        boolean hasPlayerOwnedHouses = readBool("has_player_owned_houses").orElse(false);
        boolean spinachRollBoosts = readBool("spinach_roll_boosts").orElse(false);
        boolean oldSkillDefs = readBool("old_skill_defs").orElse(false);
        boolean wantsKillStealing = readBool("wants_kill_stealing").orElse(false);
        boolean rangedGivesXpHit = readBool("ranged_gives_xp_hit").orElse(false);
        boolean onlyBasicRunes = readBool("only_basic_runes").orElse(false);
        boolean canOfferUntradeables = readBool("can_offer_untradeables").orElse(false);
        boolean canProspectFail = readBool("can_prospect_fail").orElse(false);
        boolean lacksGoldSmithing = readBool("lacks_gold_smithing").orElse(false);
        boolean npcAggroDontCheckLevel = readBool("npc_aggro_dont_check_level").orElse(false);
        boolean cantDyeCapes = readBool("cant_dye_capes").orElse(false);
        boolean retroRangedDamage = readBool("retro_ranged_damage").orElse(false);
        return new ServerConfig.Retro(
                gatherToolOnScenery,
                coinBank,
                influenceInsteadQp,
                usesClasses,
                usesPkMode,
                arriveLumbridge,
                scaledWoodcutXp,
                oldPrayXp,
                dividedGoodEvil,
                lacksPrayers,
                hasFearSpell,
                waitToReboost,
                noLevelRequirementWield,
                fermentedWine,
                oldQuestMechanics,
                canInfluenceNpcs,
                noConfirmTrades,
                shortMaxStacks,
                blockUseMagicInCombat,
                rapidCastSpells,
                meatHealLevelDependent,
                onlyRegularBones,
                sharedGatheringResources,
                hasPlayerOwnedHouses,
                spinachRollBoosts,
                oldSkillDefs,
                wantsKillStealing,
                rangedGivesXpHit,
                onlyBasicRunes,
                canOfferUntradeables,
                canProspectFail,
                lacksGoldSmithing,
                npcAggroDontCheckLevel,
                cantDyeCapes,
                retroRangedDamage);
    }

    private ServerConfig.Custom custom() {
        boolean wantCustomSprites = readBool("custom_sprites").orElse(false);
        boolean wantCustomUi = readBool("want_custom_ui").orElse(false);
        boolean wantCustomQuests = readBool("want_custom_quests").orElse(false);
        boolean spawnAuctionNpcs = readBool("spawn_auction_npcs").orElse(false);
        boolean spawnIronManNpcs = readBool("spawn_iron_man_npcs").orElse(false);
        boolean showFloatingNametags = readBool("show_floating_nametags").orElse(false);
        boolean wantClans = readBool("want_clans").orElse(false);
        boolean wantKillFeed = readBool("want_kill_feed").orElse(false);
        boolean sideMenuToggle = readBool("side_menu_toggle").orElse(false);
        boolean inventoryCountToggle = readBool("inventory_count_toggle").orElse(false);
        boolean autoMessageSwitchToggle = readBool("auto_message_switch_toggle").orElse(false);
        boolean hideLoginBoxToggle = readBool("hide_login_box_toggle").orElse(false);
        boolean batchProgression = readBool("batch_progression").orElse(false);
        boolean customImprovements = readBool("custom_improvements").orElse(false);
        boolean showTutorialSkipOption = readBool("show_tutorial_skip_option").orElse(true);
        boolean skipTutorialGivesItems = readBool("skip_tutorial_gives_items").orElse(false);
        boolean wantGlobalChat = readBool("want_global_chat").orElse(false);
        boolean wantGlobalFriend = readBool("want_global_friend").orElse(false);
        boolean wantGlobalRulesAgreement = readBool("want_global_rules_agreement").orElse(false);
        List<String> globalRules = List.of();
        if (wantGlobalRulesAgreement) {
            // ServerConfiguration.java:862-885: an unreadable file turns the agreement off.
            try {
                globalRules = readLines(dir.resolve("globalrules.txt"));
            } catch (IOException e) {
                wantGlobalRulesAgreement = false;
            }
        }
        boolean wantExperienceElixirs = readBool("want_experience_elixirs").orElse(false);
        int wantKeyboardShortcuts = readInt("want_keyboard_shortcuts").orElse(0);
        boolean wantCustomRankDisplay = readBool("want_custom_rank_display").orElse(false);
        boolean customFiremaking = readBool("custom_firemaking").orElse(false);
        boolean wantDropX = readBool("want_drop_x").orElse(false);
        boolean wantExpInfo = readBool("want_exp_info").orElse(false);
        boolean wantWoodcuttingGuild = readBool("want_woodcutting_guild").orElse(false);
        boolean wantMissingGuildGreetings = readBool("want_missing_guild_greetings").orElse(false);
        boolean wantDecanting = readBool("want_decanting").orElse(false);
        boolean playerCommands = readBool("player_commands").orElse(false);
        int npcBlocking = readInt("npc_blocking").orElse(2);
        int playerBlocking = readInt("player_blocking").orElse(1);
        boolean npcDontRetreat = readBool("npc_dont_retreat").orElse(false);
        boolean messageFullInventory = readBool("message_full_inventory").orElse(false);
        boolean wantPets = readBool("want_pets").orElse(false);
        int maxWalkingSpeed = readInt("max_walking_speed").orElse(1);
        int maxTicksUntilFullWalkingSpeed = readInt("max_ticks_until_full_walking_speed").orElse(0);
        boolean showUnidentifiedHerbNames = readBool("show_unidentified_herb_names").orElse(false);
        boolean fishingSpotsDepletable = readBool("fishing_spots_depletable").orElse(false);
        boolean improvedItemObjectNames = readBool("improved_item_object_names").orElse(false);
        boolean crystalKeyGivesXp = readBool("crystal_key_gives_xp").orElse(false);
        boolean lootedChestsStuck = readBool("looted_chests_stuck").orElse(false);
        boolean wantRunecraft = readBool("want_runecraft").orElse(false);
        boolean wantHarvesting = readBool("want_harvesting").orElse(false);
        boolean wantCustomLeather = readBool("want_custom_leather").orElse(false);
        boolean wantCustomLandscape = readBool("custom_landscape").orElse(false);
        boolean wantEquipmentTab = readBool("want_equipment_tab").orElse(false);
        boolean wantBankPresets = readBool("want_bank_presets").orElse(false);
        boolean miningRocksExtended = readBool("mining_rocks_extended").orElse(false);
        boolean wantNewRareDropTables = readBool("want_new_rare_drop_tables").orElse(false);
        boolean wantLeftclickWebs = readBool("want_leftclick_webs").orElse(false);
        boolean wantImprovedPathfinding = readBool("want_improved_pathfinding").orElse(false);
        boolean canUseCrackerOnSelf = readBool("can_use_cracker_on_self").orElse(false);
        boolean fixOverheadChat = readBool("fix_overhead_chat").orElse(false);
        boolean wantBetterJewelryCrafting = readBool("want_better_jewelry_crafting").orElse(false);
        boolean moreShaftsPerBetterLog = readBool("more_shafts_per_better_log").orElse(false);
        boolean fasterYohnus = readBool("faster_yohnus").orElse(false);
        boolean wantChainLegs = readBool("want_chain_legs").orElse(false);
        boolean wantApothecaryQol = readBool("want_apothecary_qol").orElse(false);
        boolean wantRangedFacePlayer = readBool("want_ranged_face_player").orElse(false);
        boolean wantPoisonNpcs = readBool("want_poison_npcs").orElse(false);
        boolean wantOpenpkPoints = readBool("want_openpk_points").orElse(false);
        int openpkPointsToGpRatio = readInt("openpk_points_to_gp_ratio").orElse(1);
        boolean wantPkBots = readBool("want_pk_bots").orElse(false);
        int respawnLocationX = readInt("respawn_location_x").orElse(120);
        int respawnLocationY = readInt("respawn_location_y").orElse(648);
        boolean canFeatureMembs = readBool("can_feature_membs").orElse(true);
        boolean wantOpenpkPresets = readBool("want_openpk_presets").orElse(false);
        boolean formFittingChainmail = readBool("form_fitting_chainmail").orElse(false);
        boolean wantCombatOdyssey = readBool("want_combat_odyssey").orElse(false);
        boolean wantInvisibleNpcs = readBool("want_invisible_npcs").orElse(false);
        boolean equipQuestItemsWithoutQuests = readBool("equip_quest_items_without_quests").orElse(false);
        boolean wantPacketRegister = readBool("want_packet_register").orElse(true);
        // The confs set timed_events_interval, which nothing reads.
        int timedEventInterval = readInt("timed_event_interval").orElse(30000);
        return new ServerConfig.Custom(
                wantCustomSprites,
                wantCustomUi,
                wantCustomQuests,
                spawnAuctionNpcs,
                spawnIronManNpcs,
                showFloatingNametags,
                wantClans,
                wantKillFeed,
                sideMenuToggle,
                inventoryCountToggle,
                autoMessageSwitchToggle,
                hideLoginBoxToggle,
                batchProgression,
                customImprovements,
                showTutorialSkipOption,
                skipTutorialGivesItems,
                wantGlobalChat,
                wantGlobalFriend,
                wantGlobalRulesAgreement,
                globalRules,
                wantExperienceElixirs,
                wantKeyboardShortcuts,
                wantCustomRankDisplay,
                customFiremaking,
                wantDropX,
                wantExpInfo,
                wantWoodcuttingGuild,
                wantMissingGuildGreetings,
                wantDecanting,
                playerCommands,
                npcBlocking,
                playerBlocking,
                npcDontRetreat,
                messageFullInventory,
                wantPets,
                maxWalkingSpeed,
                maxTicksUntilFullWalkingSpeed,
                showUnidentifiedHerbNames,
                fishingSpotsDepletable,
                improvedItemObjectNames,
                crystalKeyGivesXp,
                lootedChestsStuck,
                wantRunecraft,
                wantHarvesting,
                wantCustomLeather,
                wantCustomLandscape,
                wantEquipmentTab,
                wantBankPresets,
                miningRocksExtended,
                wantNewRareDropTables,
                wantLeftclickWebs,
                wantImprovedPathfinding,
                canUseCrackerOnSelf,
                fixOverheadChat,
                wantBetterJewelryCrafting,
                moreShaftsPerBetterLog,
                fasterYohnus,
                wantChainLegs,
                wantApothecaryQol,
                wantRangedFacePlayer,
                wantPoisonNpcs,
                wantOpenpkPoints,
                openpkPointsToGpRatio,
                wantPkBots,
                respawnLocationX,
                respawnLocationY,
                canFeatureMembs,
                wantOpenpkPresets,
                formFittingChainmail,
                wantCombatOdyssey,
                wantInvisibleNpcs,
                equipQuestItemsWithoutQuests,
                wantPacketRegister,
                timedEventInterval);
    }

    private ServerConfig.Party party() {
        boolean wantParties = readBool("want_parties").orElse(false);
        boolean wantPartyXpShare = readBool("want_party_xp_share").orElse(false);
        double partyAdditionalXpPercentPerPlayer = readDouble("party_additional_xp_percent_per_player").orElse(0.1);
        double partyDistancePercentDecrease = readDouble("party_distance_percent_decrease").orElse(0.05);
        double partySaveXpForSkillerPercent = readDouble("party_save_xp_for_skiller_percent").orElse(0.1);
        int partyShareMaxX = readInt("party_share_max_x").orElse(20);
        int partyShareMaxY = readInt("party_share_max_y").orElse(20);
        boolean partyShareInfiniteRange = readBool("party_share_infinite_range").orElse(false);
        boolean partyShareWithSameIp = readBool("party_share_with_same_ip").orElse(false);
        String partyShareSizeAlgorithm = readString("party_share_size_algorithm").orElse("exponential");
        String partyShareDistanceAlgorithm = readString("party_share_distance_algorithm").orElse("exponential");
        int partyMaxSizeForAdditionalXp = readInt("party_max_size_for_additional_xp").orElse(1000);
        boolean partyIronManCanShare = readBool("party_iron_man_can_share").orElse(false);
        return new ServerConfig.Party(
                wantParties,
                wantPartyXpShare,
                partyAdditionalXpPercentPerPlayer,
                partyDistancePercentDecrease,
                partySaveXpForSkillerPercent,
                partyShareMaxX,
                partyShareMaxY,
                partyShareInfiniteRange,
                partyShareWithSameIp,
                partyShareSizeAlgorithm,
                partyShareDistanceAlgorithm,
                partyMaxSizeForAdditionalXp,
                partyIronManCanShare);
    }

    private ServerConfig.Discord discord() {
        String discordAuctionWebhookUrl = readString("discord_auction_webhook_url").orElse("null");
        String discordStaffCommandsWebhookUrl = readString("discord_staff_commands_webhook_url").orElse("null");
        String discordMonitoringWebhookUrl = readString("discord_monitoring_webhook_url").orElse("null");
        String discordReportAbuseWebhookUrl = readString("discord_report_abuse_webhook_url").orElse("null");
        String discordNaughtyWordsWebhookUrl = readString("discord_naughty_words_webhook_url").orElse("null");
        String discordGeneralWebhookUrl = readString("discord_general_webhook_url").orElse("null");
        // A long field read as an int: a channel id past 2^31 stops the server (ServerConfiguration.java:679).
        long crossChatChannel = readInt("cross_chat_channel").orElse(0);
        boolean wantDiscordAuctionUpdates = readBool("want_discord_auction_updates").orElse(false) && !discordAuctionWebhookUrl.equals("null");
        boolean wantDiscordStaffCommands = readBool("want_discord_staff_commands").orElse(false) && !discordStaffCommandsWebhookUrl.equals("null");
        boolean wantDiscordMonitoringUpdates = readBool("want_discord_monitoring_updates").orElse(false) && !discordMonitoringWebhookUrl.equals("null");
        boolean wantDiscordReportAbuseUpdates = readBool("want_discord_report_abuse_updates").orElse(false) && !discordReportAbuseWebhookUrl.equals("null");
        boolean wantDiscordNaughtyWordsUpdates = readBool("want_discord_naughty_words_updates").orElse(false) && !discordNaughtyWordsWebhookUrl.equals("null");
        boolean wantDiscordGeneralLogging = readBool("want_discord_general_logging").orElse(false) && !discordGeneralWebhookUrl.equals("null");
        boolean wantDiscordBot = readBool("want_discord_bot").orElse(false) && crossChatChannel != 0;
        String monitorIp = readString("monitor_ip").orElse("localhost");
        boolean monitorOnline = readBool("monitor_online").orElse(false);
        boolean monitorAutomaticShutdown = readBool("monitor_automatic_shutdown").orElse(false);
        long discordDowntimeReportsMillisecondsDownBeforeReport = readInt("discord_downtime_reports_milliseconds_down_before_report").orElse(1000);
        int monitorIpTimeout = readInt("monitor_ip_timeout").orElse(100);
        String discordDowntimeReportWebhookUrl = readString("discord_downtime_report_webhook_url").orElse("null");
        boolean wantDiscordDowntimeReports = readBool("want_discord_downtime_reports").orElse(false) && !discordDowntimeReportWebhookUrl.equals("null");
        return new ServerConfig.Discord(
                discordAuctionWebhookUrl,
                discordStaffCommandsWebhookUrl,
                discordMonitoringWebhookUrl,
                discordReportAbuseWebhookUrl,
                discordNaughtyWordsWebhookUrl,
                discordGeneralWebhookUrl,
                crossChatChannel,
                wantDiscordAuctionUpdates,
                wantDiscordStaffCommands,
                wantDiscordMonitoringUpdates,
                wantDiscordReportAbuseUpdates,
                wantDiscordNaughtyWordsUpdates,
                wantDiscordGeneralLogging,
                wantDiscordBot,
                monitorIp,
                monitorOnline,
                monitorAutomaticShutdown,
                discordDowntimeReportsMillisecondsDownBeforeReport,
                monitorIpTimeout,
                discordDowntimeReportWebhookUrl,
                wantDiscordDowntimeReports);
    }

    private ServerConfig.Bank bank() {
        boolean rightClickBank = readBool("right_click_bank").orElse(false);
        boolean wantCustomBanks = readBool("want_custom_banks").orElse(false);
        boolean wantBankPins = readBool("want_bank_pins").orElse(false);
        boolean tolerateBankPins = readBool("tolerate_bank_pins").orElse(false);
        if (wantBankPins && tolerateBankPins) {
            // ServerConfiguration.java:710-713
            tolerateBankPins = false;
        }
        boolean wantBankNotes = readBool("want_bank_notes").orElse(false);
        boolean wantCertDeposit = readBool("want_cert_deposit").orElse(false);
        boolean wantCerterBankExchange = readBool("want_certer_bank_exchange").orElse(false);
        boolean wantCertAsNotes = readBool("want_cert_as_notes").orElse(false);
        boolean rightClickTrade = readBool("right_click_trade").orElse(false);
        return new ServerConfig.Bank(
                rightClickBank,
                wantCustomBanks,
                wantBankPins,
                tolerateBankPins,
                wantBankNotes,
                wantCertDeposit,
                wantCerterBankExchange,
                wantCertAsNotes,
                rightClickTrade);
    }

    private ServerConfig.Kills kills() {
        boolean npcKillList = readBool("npc_kill_list").orElse(false);
        boolean npcKillListLookupOnly = readBool("npc_kill_list_lookup_only").orElse(false);
        boolean npcKillMessages = readBool("npc_kill_messages").orElse(false);
        boolean npcKillMessagesFilter = readBool("npc_kill_messages_filter").orElse(false);
        String npcKillMessagesNpcs = readString("npc_kill_messages_npcs").orElse("King Black Dragon,Black Dragon");
        boolean npcKillLogging = readBool("npc_kill_logging").orElse(true);
        boolean valuableDropMessages = readBool("valuable_drop_messages").orElse(false);
        double valuableDropRatio = readDouble("valuable_drop_ratio").orElse(0.0);
        boolean valuableDropExtras = readBool("valuable_drop_extras").orElse(false);
        String valuableDropItems = readString("valuable_drop_items").orElse("Half of a key,Half Dragon Square Shield");
        List<String> valuableDrops = List.of(valuableDropItems.split(","));
        return new ServerConfig.Kills(
                npcKillList,
                npcKillListLookupOnly,
                npcKillMessages,
                npcKillMessagesFilter,
                npcKillMessagesNpcs,
                npcKillLogging,
                valuableDropMessages,
                valuableDropRatio,
                valuableDropExtras,
                valuableDrops);
    }

    private ServerConfig.Checks checks() {
        boolean strictCheckAll = readBool("strict_check_all").orElse(true);
        boolean strictPdartCheck = readBool("strict_pdart_check").orElse(true);
        boolean strictPknifeCheck = readBool("strict_pknife_check").orElse(true);
        boolean strictPspearCheck = readBool("strict_pspear_check").orElse(true);
        boolean looseShallowWaterCheck = readBool("loose_shallow_water_check").orElse(false);
        return new ServerConfig.Checks(
                strictCheckAll,
                strictPdartCheck,
                strictPknifeCheck,
                strictPspearCheck,
                looseShallowWaterCheck);
    }

    private ServerConfig.Events events() {
        boolean wantGianneBadge = readBool("want_gianne_badge").orElse(false);
        boolean wantBlurberryBadge = readBool("want_blurberry_badge").orElse(false);
        boolean wantExtendedCatsBehavior = readBool("want_extended_cats_behavior").orElse(false);
        boolean wantBarterWormbrains = readBool("want_barter_wormbrains").orElse(false);
        boolean lockedPostQuestRegionsAccessible = readBool("locked_post_quest_regions_accessible").orElse(false);
        boolean canRetrievePostQuestItems = readBool("can_retrieve_post_quest_items").orElse(false);
        boolean estersBunniesEvent = readBool("esters_bunnies").orElse(false);
        boolean estersBunniesStingyDuck = readBool("esters_bunnies_stingy_duck").orElse(false);
        boolean miceToMeetYouEvent = readBool("mice_to_meet_you").orElse(false);
        boolean wantMiceToMeetYouNoRats = readBool("mice_to_meet_you_no_rats").orElse(false);
        boolean deathIsland = readBool("death_island").orElse(false);
        boolean prideMonth = readBool("pride_month").orElse(false);
        boolean aBoneToPick = readBool("a_bone_to_pick").orElse(false);
        boolean aLumbridgeCarol = readBool("a_lumbridge_carol").orElse(false);
        boolean armyOfObscurity = readBool("army_of_obscurity").orElse(false);
        return new ServerConfig.Events(
                wantGianneBadge,
                wantBlurberryBadge,
                wantExtendedCatsBehavior,
                wantBarterWormbrains,
                lockedPostQuestRegionsAccessible,
                canRetrievePostQuestItems,
                estersBunniesEvent,
                estersBunniesStingyDuck,
                miceToMeetYouEvent,
                wantMiceToMeetYouNoRats,
                deathIsland,
                prideMonth,
                aBoneToPick,
                aLumbridgeCarol,
                armyOfObscurity);
    }

    private Optional<Integer> readInt(String key) {
        Optional<String> value = settings.get(key);
        try {
            return value.map(Integer::parseInt);
        } catch (NumberFormatException e) {
            throw new ConfigException("Error reading value for key \"" + key + "\" " + e.getMessage()
                    + ". Should be an integer. Terminating server.", e);
        }
    }

    private Optional<Double> readDouble(String key) {
        Optional<String> value = settings.get(key);
        try {
            return value.map(Double::parseDouble);
        } catch (NumberFormatException e) {
            throw new ConfigException("Error reading value for key \"" + key + "\" " + e.getMessage()
                    + ". Should be a double. Terminating server.", e);
        }
    }

    private Optional<Boolean> readBool(String key) {
        Optional<String> value = settings.get(key);
        if (value.isPresent()) {
            String v = value.get();
            if (v.compareToIgnoreCase("true") == 0 || v.compareToIgnoreCase("false") == 0) {
                return Optional.of(Boolean.parseBoolean(v));
            }
            throw new ConfigException("Error reading value for key \"" + key + "\" for input string \"" + v + ".\""
                    + " Should be true or false. Terminating server.");
        }
        return Optional.empty();
    }

    private Optional<String> readString(String key) {
        return settings.get(key);
    }

    /** {@code BufferedReader.readLine} over a {@code FileReader}: the platform charset, bad bytes replaced. */
    private static List<String> readLines(Path file) throws IOException {
        List<String> lines = new ArrayList<>();
        try (BufferedReader in = new BufferedReader(new InputStreamReader(Files.newInputStream(file), Charset.defaultCharset()))) {
            for (String line = in.readLine(); line != null; line = in.readLine()) {
                lines.add(line);
            }
        }
        return List.copyOf(lines);
    }
}
