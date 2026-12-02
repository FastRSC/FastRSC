package fastrsc.world.config;

import java.util.List;

/**
 * A world's settings, as upstream's {@code ServerConfiguration.initConfig} reads them from its
 * {@code .conf} files ({@code ServerConfiguration.java:376-762}). One component per field upstream
 * assigns, named after that field; {@link ConfigParser} shows which key feeds each one, and where the
 * key differs from the field's name.
 *
 * <p>Fields upstream never assigns from a key are not here: {@code DEBUG}, {@code AVATAR_DIR},
 * {@code MESSAGE_PREFIX}, {@code BAD_SYNTAX_PREFIX}, {@code CONFIG_DIR}, {@code START_TIME} and the two
 * network exception lists keep their initialisers ({@code ServerConfiguration.java:22-363}).
 *
 * @param configFile the file the settings came from, as upstream names it: {@code local.conf}, the
 *     world's conf, or {@code "Default values"}
 */
public record ServerConfig(
        String configFile,
        Database database,
        Game game,
        Client client,
        Retro retro,
        Custom custom,
        Party party,
        Discord discord,
        Bank bank,
        Kills kills,
        Checks checks,
        Events events) {

    /** Database and TLS settings (ServerConfiguration.java:391-400). */
    public record Database(
            DatabaseType dbType,
            String dbName,
            String dbHost,
            String dbUser,
            String dbPass,
            String dbTablePrefix,
            String sslServerCertPath,
            String sslServerKeyPath) {}

    /** World settings (ServerConfiguration.java:403-503). */
    public record Game(
            String serverName,
            String serverNameWelcome,
            String welcomeText,
            boolean displayLogoSprite,
            String logoSpriteId,
            int gameTick,
            int walkingTick,
            int millisecondsBetweenCasts,
            boolean wantCustomWalkSpeed,
            int idleTimer,
            int autoSave,
            int clientVersion,
            boolean enforceCustomClientVersion,
            int serverPort,
            int wsServerPort,
            boolean wantFeatureWebsockets,
            int maxConnectionsPerIp,
            int maxConnectionsPerSecond,
            int maxPacketsPerSecond,
            int maxLoginsPerSecond,
            int maxLoginsPerServerPerTick,
            int maxPasswordGuessesPerFiveMinutes,
            int networkFloodIpBanMinutes,
            int maxPlayers,
            int maxPlayersPerIp,
            int sessionIdSenderTimer,
            boolean avatarGenerator,
            boolean memberWorld,
            boolean wantPcapLogging,
            boolean wantThreadingBreakPidPriority,
            boolean breakNpcLocationCache,
            int worldNumber,
            int playerLevelLimit,
            boolean wantExperienceCap,
            int experienceLimit,
            double combatExpRate,
            double skillingExpRate,
            double wildernessBoost,
            double skullBoost,
            boolean isDoubleExp,
            double npcRespawnMultiplier,
            boolean wantRegistrationLimit,
            int registrationLimitCount,
            int packetLimit,
            boolean isLocalhostRestricted,
            int globalMessageCooldown,
            int globalMessageTotalLevelReq,
            int globalMessageReadingTotalLevelReq,
            boolean wantFatigue,
            boolean warnExcessiveCaptchaFailure,
            boolean loadPrerenderedSleepwords,
            boolean loadSpecialPrerenderedSleepwords,
            int stopSkillingFatigued,
            int aggroRange,
            int characterCreationMode,
            int ringOfRecoilLimit,
            int ringOfForgingUses,
            int dwarvenRingUses,
            int dwarvenRingBonus,
            int locationData,
            boolean wantFixedBrokenMechanics,
            boolean wantDecoratedModRoom,
            boolean wantAutoServerShutdown,
            int restartHour,
            boolean wantResetEvent,
            int basedMapData,
            int basedConfigData,
            boolean featuresSleep,
            int restrictItemId,
            int restrictSceneryId,
            int combatLevelNonMeleeMask,
            boolean osrsCombatMelee,
            boolean osrsCombatRanged,
            boolean santaGivesPresents,
            boolean usesRetroStockSensitivity,
            boolean pidlessCatching,
            int pvmCatchingDistance,
            int pvpCatchingDistance,
            int pvpReattackTimer,
            int maxPvpMeleeAttackDistance,
            int babyModeLevelThreshold,
            boolean shufflePidOrder,
            int shufflePidOrderInterval,
            int spellRangeDistance,
            boolean wantCorrectedSkillingXp,
            int summonAllPlayerLimit,
            boolean serverSidedWordFiltering,
            boolean serverSidedWordSpaceFiltering) {}

    /** What the client is told to show (ServerConfiguration.java:506-534). */
    public record Client(
            int viewDistance,
            boolean zoomViewToggle,
            boolean fogToggle,
            boolean groundItemToggle,
            boolean groundItemNames,
            boolean wantNatureRuneProtection,
            boolean menuCombatStyleToggle,
            boolean fightmodeSelectorToggle,
            boolean experienceCounterToggle,
            boolean experienceDropsToggle,
            boolean itemsOnDeathMenu,
            boolean showRoofToggle,
            boolean showUndergroundFlickerToggle,
            boolean wantSkillMenus,
            boolean wantQuestMenus,
            boolean wantQuestStartedIndicator,
            boolean wantHideIp,
            boolean wantRemember,
            int fps,
            boolean wantEmail,
            boolean allowResize,
            boolean lenientContactDetails,
            boolean charNameCanContainMod,
            boolean charNameCanEqualGlobal,
            boolean disableMinimapRotation,
            boolean allowBeardedLadies,
            boolean wantBuggedClawsXp,
            boolean healstatOnCurrentStat,
            boolean npcKillCounters) {}

    /** Retro features (ServerConfiguration.java:537-571). */
    public record Retro(
            boolean gatherToolOnScenery,
            boolean coinBank,
            boolean influenceInsteadQp,
            boolean usesClasses,
            boolean usesPkMode,
            boolean arriveLumbridge,
            boolean scaledWoodcutXp,
            boolean oldPrayXp,
            boolean dividedGoodEvil,
            boolean lacksPrayers,
            boolean hasFearSpell,
            boolean waitToReboost,
            boolean noLevelRequirementWield,
            boolean fermentedWine,
            boolean oldQuestMechanics,
            boolean canInfluenceNpcs,
            boolean noConfirmTrades,
            boolean shortMaxStacks,
            boolean blockUseMagicInCombat,
            boolean rapidCastSpells,
            boolean meatHealLevelDependent,
            boolean onlyRegularBones,
            boolean sharedGatheringResources,
            boolean hasPlayerOwnedHouses,
            boolean spinachRollBoosts,
            boolean oldSkillDefs,
            boolean wantsKillStealing,
            boolean rangedGivesXpHit,
            boolean onlyBasicRunes,
            boolean canOfferUntradeables,
            boolean canProspectFail,
            boolean lacksGoldSmithing,
            boolean npcAggroDontCheckLevel,
            boolean cantDyeCapes,
            boolean retroRangedDamage) {}

    /**
     * Custom features (ServerConfiguration.java:574-649).
     *
     * @param globalRules the lines of {@code globalrules.txt}, read only while
     *     {@code wantGlobalRulesAgreement}; empty otherwise
     */
    public record Custom(
            boolean wantCustomSprites,
            boolean wantCustomUi,
            boolean wantCustomQuests,
            boolean spawnAuctionNpcs,
            boolean spawnIronManNpcs,
            boolean showFloatingNametags,
            boolean wantClans,
            boolean wantKillFeed,
            boolean sideMenuToggle,
            boolean inventoryCountToggle,
            boolean autoMessageSwitchToggle,
            boolean hideLoginBoxToggle,
            boolean batchProgression,
            boolean customImprovements,
            boolean showTutorialSkipOption,
            boolean skipTutorialGivesItems,
            boolean wantGlobalChat,
            boolean wantGlobalFriend,
            boolean wantGlobalRulesAgreement,
            List<String> globalRules,
            boolean wantExperienceElixirs,
            int wantKeyboardShortcuts,
            boolean wantCustomRankDisplay,
            boolean customFiremaking,
            boolean wantDropX,
            boolean wantExpInfo,
            boolean wantWoodcuttingGuild,
            boolean wantMissingGuildGreetings,
            boolean wantDecanting,
            boolean playerCommands,
            int npcBlocking,
            int playerBlocking,
            boolean npcDontRetreat,
            boolean messageFullInventory,
            boolean wantPets,
            int maxWalkingSpeed,
            int maxTicksUntilFullWalkingSpeed,
            boolean showUnidentifiedHerbNames,
            boolean fishingSpotsDepletable,
            boolean improvedItemObjectNames,
            boolean crystalKeyGivesXp,
            boolean lootedChestsStuck,
            boolean wantRunecraft,
            boolean wantHarvesting,
            boolean wantCustomLeather,
            boolean wantCustomLandscape,
            boolean wantEquipmentTab,
            boolean wantBankPresets,
            boolean miningRocksExtended,
            boolean wantNewRareDropTables,
            boolean wantLeftclickWebs,
            boolean wantImprovedPathfinding,
            boolean canUseCrackerOnSelf,
            boolean fixOverheadChat,
            boolean wantBetterJewelryCrafting,
            boolean moreShaftsPerBetterLog,
            boolean fasterYohnus,
            boolean wantChainLegs,
            boolean wantApothecaryQol,
            boolean wantRangedFacePlayer,
            boolean wantPoisonNpcs,
            boolean wantOpenpkPoints,
            int openpkPointsToGpRatio,
            boolean wantPkBots,
            int respawnLocationX,
            int respawnLocationY,
            boolean canFeatureMembs,
            boolean wantOpenpkPresets,
            boolean formFittingChainmail,
            boolean wantCombatOdyssey,
            boolean wantInvisibleNpcs,
            boolean equipQuestItemsWithoutQuests,
            boolean wantPacketRegister,
            int timedEventInterval) {}

    /** Party settings (ServerConfiguration.java:652-670). */
    public record Party(
            boolean wantParties,
            boolean wantPartyXpShare,
            double partyAdditionalXpPercentPerPlayer,
            double partyDistancePercentDecrease,
            double partySaveXpForSkillerPercent,
            int partyShareMaxX,
            int partyShareMaxY,
            boolean partyShareInfiniteRange,
            boolean partyShareWithSameIp,
            String partyShareSizeAlgorithm,
            String partyShareDistanceAlgorithm,
            int partyMaxSizeForAdditionalXp,
            boolean partyIronManCanShare) {}

    /** Discord and monitoring (ServerConfiguration.java:673-703). */
    public record Discord(
            String discordAuctionWebhookUrl,
            String discordStaffCommandsWebhookUrl,
            String discordMonitoringWebhookUrl,
            String discordReportAbuseWebhookUrl,
            String discordNaughtyWordsWebhookUrl,
            String discordGeneralWebhookUrl,
            long crossChatChannel,
            boolean wantDiscordAuctionUpdates,
            boolean wantDiscordStaffCommands,
            boolean wantDiscordMonitoringUpdates,
            boolean wantDiscordReportAbuseUpdates,
            boolean wantDiscordNaughtyWordsUpdates,
            boolean wantDiscordGeneralLogging,
            boolean wantDiscordBot,
            String monitorIp,
            boolean monitorOnline,
            boolean monitorAutomaticShutdown,
            long discordDowntimeReportsMillisecondsDownBeforeReport,
            int monitorIpTimeout,
            String discordDowntimeReportWebhookUrl,
            boolean wantDiscordDowntimeReports) {}

    /** Bank and shop (ServerConfiguration.java:706-720). */
    public record Bank(
            boolean rightClickBank,
            boolean wantCustomBanks,
            boolean wantBankPins,
            boolean tolerateBankPins,
            boolean wantBankNotes,
            boolean wantCertDeposit,
            boolean wantCerterBankExchange,
            boolean wantCertAsNotes,
            boolean rightClickTrade) {}

    /**
     * NPC kills and valuable drops (ServerConfiguration.java:723-735).
     *
     * @param valuableDrops the {@code valuable_drop_items} key split on commas
     */
    public record Kills(
            boolean npcKillList,
            boolean npcKillListLookupOnly,
            boolean npcKillMessages,
            boolean npcKillMessagesFilter,
            String npcKillMessagesNpcs,
            boolean npcKillLogging,
            boolean valuableDropMessages,
            double valuableDropRatio,
            boolean valuableDropExtras,
            List<String> valuableDrops) {}

    /** Glitch checks (ServerConfiguration.java:738-742). */
    public record Checks(
            boolean strictCheckAll,
            boolean strictPdartCheck,
            boolean strictPknifeCheck,
            boolean strictPspearCheck,
            boolean looseShallowWaterCheck) {}

    /**
     * Custom quests, minigames and events (ServerConfiguration.java:745-759).
     *
     * @param prideMonth the {@code pride_month} key as set. Upstream also requires the month to be June
     *     when it parses the config ({@code ServerConfiguration.java:756}); that check belongs to the
     *     boot, which owns the clock.
     */
    public record Events(
            boolean wantGianneBadge,
            boolean wantBlurberryBadge,
            boolean wantExtendedCatsBehavior,
            boolean wantBarterWormbrains,
            boolean lockedPostQuestRegionsAccessible,
            boolean canRetrievePostQuestItems,
            boolean estersBunniesEvent,
            boolean estersBunniesStingyDuck,
            boolean miceToMeetYouEvent,
            boolean wantMiceToMeetYouNoRats,
            boolean deathIsland,
            boolean prideMonth,
            boolean aBoneToPick,
            boolean aLumbridgeCarol,
            boolean armyOfObscurity) {}
}
