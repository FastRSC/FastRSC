package fastrsc.server.protocol;

import fastrsc.world.config.ServerConfig;
import java.math.BigInteger;

/**
 * The custom client's server configs, opcode 19 (ActionSender.java:797-904): ninety settings in a
 * fixed order, each a byte or a newline-ended string. The same frame answers a config request before
 * login and opens world entry.
 */
public final class ServerConfigs {

    public static final int OPCODE = 19;

    private ServerConfigs() {}

    /**
     * @param prideMonth {@code PRIDE_MONTH} as the boot decided it: the key, and the month of wall time
     *     at boot being June (ServerConfiguration.java:756)
     */
    public static byte[] frame(ServerConfig config, boolean prideMonth, BigInteger rsaExponent, BigInteger rsaModulus) {
        ServerConfig.Game g = config.game();
        ServerConfig.Client cl = config.client();
        ServerConfig.Custom cu = config.custom();
        ServerConfig.Bank b = config.bank();
        ServerConfig.Party pa = config.party();
        ServerConfig.Events ev = config.events();
        int stepsPerFrame = stepsPerFrame(config);
        Out o = new Out(OPCODE);
        o.writeString(g.serverName());
        o.writeString(g.serverNameWelcome());
        o.writeByte((byte) g.playerLevelLimit());
        o.writeByte(bit(cu.spawnAuctionNpcs()));
        o.writeByte(bit(cu.spawnIronManNpcs()));
        o.writeByte(bit(cu.showFloatingNametags()));
        o.writeByte(bit(cu.wantClans()));
        o.writeByte(bit(cu.wantKillFeed()));
        o.writeByte(bit(cl.fogToggle()));
        o.writeByte(bit(cl.groundItemToggle()));
        o.writeByte(bit(cu.autoMessageSwitchToggle()));
        o.writeByte(bit(cu.batchProgression()));
        o.writeByte(bit(cu.sideMenuToggle()));
        o.writeByte(bit(cu.inventoryCountToggle()));
        o.writeByte(bit(cl.zoomViewToggle()));
        o.writeByte(bit(cl.menuCombatStyleToggle()));
        o.writeByte(bit(cl.fightmodeSelectorToggle()));
        o.writeByte(bit(cl.experienceCounterToggle()));
        o.writeByte(bit(cl.experienceDropsToggle()));
        o.writeByte(bit(cl.itemsOnDeathMenu()));
        o.writeByte(bit(cl.showRoofToggle()));
        o.writeByte(bit(cl.wantHideIp()));
        o.writeByte(bit(cl.wantRemember()));
        o.writeByte(bit(cu.wantGlobalChat()));
        o.writeByte(bit(cl.wantSkillMenus()));
        o.writeByte(bit(cl.wantQuestMenus()));
        o.writeByte(bit(cu.wantExperienceElixirs()));
        o.writeByte((byte) cu.wantKeyboardShortcuts());
        o.writeByte(bit(b.wantCustomBanks()));
        o.writeByte(bit(b.wantBankPins() || b.tolerateBankPins()));
        o.writeByte(bit(b.wantBankNotes()));
        o.writeByte(bit(b.wantCertDeposit()));
        o.writeByte(bit(cu.customFiremaking()));
        o.writeByte(bit(cu.wantDropX()));
        o.writeByte(bit(cu.wantExpInfo()));
        o.writeByte(bit(cu.wantWoodcuttingGuild()));
        o.writeByte(bit(cu.wantDecanting()));
        o.writeByte(bit(b.wantCerterBankExchange()));
        o.writeByte(bit(cu.wantCustomRankDisplay()));
        o.writeByte(bit(b.rightClickBank()));
        o.writeByte(bit(cu.fixOverheadChat()));
        o.writeString(g.welcomeText());
        o.writeByte(bit(g.memberWorld()));
        o.writeByte(bit(g.displayLogoSprite()));
        o.writeString(g.logoSpriteId());
        o.writeByte((byte) cl.fps());
        o.writeByte(bit(cl.wantEmail()));
        o.writeByte(bit(g.wantRegistrationLimit()));
        o.writeByte(bit(cl.allowResize()));
        o.writeByte(bit(cl.lenientContactDetails()));
        o.writeByte(bit(g.wantFatigue()));
        o.writeByte(bit(cu.wantCustomSprites()));
        o.writeByte(bit(cu.playerCommands()));
        o.writeByte(bit(cu.wantPets()));
        o.writeByte((byte) cu.maxWalkingSpeed());
        o.writeByte(bit(cu.showUnidentifiedHerbNames()));
        o.writeByte(bit(cl.wantQuestStartedIndicator()));
        o.writeByte(bit(cu.fishingSpotsDepletable()));
        o.writeByte(bit(cu.improvedItemObjectNames()));
        o.writeByte(bit(cu.wantRunecraft()));
        o.writeByte(bit(cu.wantCustomLandscape()));
        o.writeByte(bit(cu.wantEquipmentTab()));
        o.writeByte(bit(cu.wantBankPresets()));
        o.writeByte(bit(pa.wantParties()));
        o.writeByte(bit(cu.miningRocksExtended()));
        o.writeByte((byte) stepsPerFrame);
        o.writeByte(bit(cu.wantLeftclickWebs()));
        o.writeByte(bit(cl.npcKillCounters()));
        o.writeByte(bit(cu.wantCustomUi()));
        o.writeByte(bit(cu.wantGlobalFriend()));
        o.writeByte((byte) g.characterCreationMode());
        o.writeByte((byte) g.skillingExpRate());
        o.writeByte(bit(cu.wantHarvesting()));
        o.writeByte(bit(cu.hideLoginBoxToggle()));
        o.writeByte(bit(cu.wantGlobalFriend()));
        o.writeByte(bit(b.rightClickTrade()));
        o.writeByte(bit(g.featuresSleep()));
        o.writeByte(bit(ev.wantExtendedCatsBehavior()));
        o.writeByte(bit(b.wantCertAsNotes()));
        o.writeByte(bit(cu.wantOpenpkPoints()));
        o.writeByte((byte) cu.openpkPointsToGpRatio());
        o.writeByte(bit(cu.wantOpenpkPresets()));
        o.writeByte(bit(cl.showUndergroundFlickerToggle()));
        o.writeByte(bit(cl.disableMinimapRotation()));
        o.writeByte(bit(cl.allowBeardedLadies()));
        o.writeByte(bit(prideMonth));
        o.writeString(rsaExponent.toString());
        o.writeString(rsaModulus.toString());
        o.writeByte(bit(cl.groundItemNames()));
        o.writeByte(bit(cl.wantNatureRuneProtection()));
        return o.frame();
    }

    /** The client's C_MOVE_PER_FRAME, the frame's 66th value. */
    public static int stepsPerFrame(ServerConfig config) {
        ServerConfig.Game g = config.game();
        return g.wantCustomWalkSpeed()
                ? (int) Math.round(4.0f * 640.0f / (double) g.walkingTick())
                : (int) Math.round(4.0f * 640.0f / (double) g.gameTick());
    }

    private static int bit(boolean b) {
        return b ? 1 : 0;
    }
}
