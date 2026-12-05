package fastrsc.world;

import fastrsc.world.config.ServerConfig;

/**
 * The settings a world image depends on: the ones {@code EntityHandler.load}, {@code WorldLoader} and
 * {@code WorldPopulator} read. Worlds whose configs agree on all of them can share one image.
 */
public record ImageKey(
        int basedConfigData,
        int basedMapData,
        boolean memberWorld,
        boolean wantCustomLandscape,
        int locationData,
        boolean lacksPrayers,
        boolean oldSkillDefs,
        boolean rightClickTrade,
        boolean wantEquipmentTab,
        boolean wantCustomSprites,
        boolean wantRunecraft,
        boolean wantHarvesting,
        boolean wantCustomQuests,
        boolean wantWoodcuttingGuild,
        boolean wantOpenpkPoints,
        boolean wantPkBots,
        boolean spawnAuctionNpcs,
        boolean spawnIronManNpcs,
        boolean wantFixedBrokenMechanics,
        boolean wantDecoratedModRoom,
        boolean deathIsland,
        boolean miceToMeetYouEvent,
        boolean wantMiceToMeetYouNoRats,
        boolean estersBunniesEvent,
        boolean aLumbridgeCarol,
        boolean armyOfObscurity,
        int restrictItemId) {

    public static ImageKey of(ServerConfig c) {
        return new ImageKey(
                c.game().basedConfigData(),
                c.game().basedMapData(),
                c.game().memberWorld(),
                c.custom().wantCustomLandscape(),
                c.game().locationData(),
                c.retro().lacksPrayers(),
                c.retro().oldSkillDefs(),
                c.bank().rightClickTrade(),
                c.custom().wantEquipmentTab(),
                c.custom().wantCustomSprites(),
                c.custom().wantRunecraft(),
                c.custom().wantHarvesting(),
                c.custom().wantCustomQuests(),
                c.custom().wantWoodcuttingGuild(),
                c.custom().wantOpenpkPoints(),
                c.custom().wantPkBots(),
                c.custom().spawnAuctionNpcs(),
                c.custom().spawnIronManNpcs(),
                c.game().wantFixedBrokenMechanics(),
                c.game().wantDecoratedModRoom(),
                c.events().deathIsland(),
                c.events().miceToMeetYouEvent(),
                c.events().wantMiceToMeetYouNoRats(),
                c.events().estersBunniesEvent(),
                c.events().aLumbridgeCarol(),
                c.events().armyOfObscurity(),
                c.game().restrictItemId());
    }
}
